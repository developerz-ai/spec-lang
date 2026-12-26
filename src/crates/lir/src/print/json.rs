//! The LIR as one JSON document, for tools and printers written outside
//! Rust. Every node is an object with `"node"` naming its kind; every
//! expression has `"ty"`. Keys keep a fixed order, so output is byte-stable.

use crate::manifest::{KindUse, Manifest, Named, Note, NoteArg, NoteValue};
use crate::node::*;
use crate::program::*;
use crate::ty::{DTy, GenericArg, LTy};
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{
    Backoff, Brand, FnId, Level, Listener, Mentions, Open, Over, RowOp, RowOps, RuleId, StateId, Who, dim_text,
};
use spec_lang_wire::{Json, Object};
use spec_lang_world::{Automaton, Fitting};

fn arr<T, J: Into<Json>>(xs: &[T], f: impl Fn(&T) -> J) -> Json {
    xs.iter().map(f).collect()
}

fn thing(t: &Thing) -> Object {
    let param = |(r, i): &(RuleId, usize)| Object::new().set("rule", r.0).set_opt("param", i128::try_from(*i).ok());
    Object::new().set("states", arr(&t.states, |s| s.0)).set("params", arr(&t.params, param))
}

fn mentions(m: &Mentions) -> Object {
    let Mentions { ints, times, dates, urls, decimals, texts, consts } = m;
    Object::new()
        .set("ints", arr(ints, |n| *n))
        .set("times", arr(times, |n| *n))
        .set("dates", arr(dates, |d| d.days()))
        .set("urls", arr(urls, |t| t.clone()))
        .set("decimals", arr(decimals, |n| n.text(None)))
        .set("texts", arr(texts, |t| t.clone()))
        .set("consts", arr(consts, |c| c.0))
}

/// The parts of a layout that share a room.
fn layout(l: &Layout) -> Object {
    let open = arr(&l.open, |(field, open)| match open {
        Open::Counted { count, each } => node("counted").set("field", *field).set("count", *count).set("each", *each),
        Open::Rest => node("rest").set("field", *field),
    });
    Object::new().set("room", l.room).set("open", open)
}

fn node(kind: &str) -> Object {
    Object::new().set("node", kind)
}

fn rules(rs: &[spec_lang_ir::RuleId]) -> Json {
    arr(rs, |r| r.0)
}

/// What an id is an id of: a type of the program, or a name no type has.
fn brand(of: Object, b: &Brand) -> Object {
    match b {
        Brand::Type(id) => of.set("type", id.0),
        Brand::Name(name) => of.set("name", name),
        Brand::Param(i) => of.set("param", *i),
    }
}

pub fn lty(t: &LTy) -> Object {
    let k = |n: &str| Object::new().set("ty", n);
    match t {
        LTy::Unit => k("Unit"),
        LTy::Bool => k("Bool"),
        LTy::Int => k("Int"),
        LTy::Text => k("Text"),
        LTy::Time => k("Time"),
        LTy::Decimal { scale } => k("Decimal").set("scale", *scale),
        LTy::Exact => k("Exact"),
        LTy::Word(w) => k("Word").set("word", w.name()),
        LTy::Id(of) => brand(k("Id"), of),
        LTy::Date => k("Date"),
        LTy::Url => k("Url"),
        LTy::Token => k("Token"),
        LTy::Regex => k("Regex"),
        LTy::Float => k("Float"),
        LTy::Bytes => k("Bytes"),
        LTy::Data => k("Data"),
        LTy::Qty(x, unit) => k("Qty").set("of", lty(x)).set("unit", dim_text(unit)),
        LTy::Named(id) => k("Named").set("type", id.0),
        LTy::Option(x) => k("Option").set("of", lty(x)),
        LTy::List(x) => k("List").set("of", lty(x)),
        LTy::Array(x, n) => k("Array").set("of", lty(x)).set("size", *n),
        LTy::Atomic(x) => k("Atomic").set("of", lty(x)),
        LTy::Set(x) => k("Set").set("of", lty(x)),
        LTy::Map(a, b) => k("Map").set("key", lty(a)).set("value", lty(b)),
        LTy::Tuple(ts) => k("Tuple").set("items", arr(ts, lty)),
        LTy::Outcome(x) => k("Outcome").set("of", lty(x)),
        // A range of `Int` says no more.
        LTy::Range(x) if **x == LTy::Int => k("Range"),
        LTy::Range(x) => k("Range").set("of", lty(x)),
        LTy::Func(ps, r) => k("Func").set("params", arr(ps, lty)).set("result", lty(r)),
        LTy::Event(rs) => k("Event").set("rules", rules(rs)),
        LTy::Reply(rs) => k("Reply").set("rules", rules(rs)),
        LTy::Failure => k("Failure"),
        LTy::Step(rs) => k("Step").set("rules", rules(rs)),
        LTy::World => k("World"),
        LTy::Trace(rs) => k("Trace").set("rules", rules(rs)),
        LTy::Never => k("Never"),
    }
}

pub fn dty(t: &DTy) -> Object {
    let k = |n: &str| Object::new().set("ty", n);
    match t {
        DTy::Unit => k("Unit"),
        DTy::Bool => k("Bool"),
        DTy::Int => k("Int"),
        DTy::Text => k("Text"),
        DTy::Time => k("Time"),
        DTy::Decimal { scale } => k("Decimal").set("scale", *scale),
        DTy::Exact => k("Exact"),
        DTy::Word(w) => k("Word").set("word", w.name()),
        DTy::Id(of) => brand(k("Id"), of),
        DTy::Date => k("Date"),
        DTy::Url => k("Url"),
        DTy::Token => k("Token"),
        DTy::Regex => k("Regex"),
        DTy::Float => k("Float"),
        DTy::Bytes => k("Bytes"),
        DTy::Data => k("Data"),
        DTy::Qty(x, unit) => k("Qty").set("of", dty(x)).set("unit", dim_text(unit)),
        DTy::Named(id) => k("Named").set("type", id.0),
        DTy::Option(x) => k("Option").set("of", dty(x)),
        DTy::List(x) => k("List").set("of", dty(x)),
        DTy::Array(x, n) => k("Array").set("of", dty(x)).set("size", *n),
        DTy::Atomic(x) => k("Atomic").set("of", dty(x)),
        DTy::Set(x) => k("Set").set("of", dty(x)),
        DTy::Map(a, b) => k("Map").set("key", dty(a)).set("value", dty(b)),
        DTy::Tuple(ts) => k("Tuple").set("items", arr(ts, dty)),
        DTy::Range { lo, hi, inclusive } => k("Range").set("lo", *lo).set("hi", *hi).set("inclusive", *inclusive),
        DTy::Between { of, lo, hi, inclusive } => {
            k("Between").set("of", dty(of)).set("lo", *lo).set("hi", *hi).set("inclusive", *inclusive)
        }
        DTy::FloatRange { of, lo, hi, inclusive } => k("FloatRange")
            .set("of", dty(of))
            .set("lo", lo.to_string())
            .set("hi", hi.to_string())
            .set("inclusive", *inclusive),
        DTy::Len { of, lo, hi } => k("Len").set("of", dty(of)).set("lo", *lo).set("hi", *hi),
        DTy::Unchecked(t) => k("Unchecked").set("of", lty(t)),
        DTy::Func(ps, r) => k("Func").set("params", arr(ps, lty)).set("result", lty(r)),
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
        PathStep::Field { ty, index } => node("field").set("type", ty.0).set("index", *index),
        PathStep::TupleItem(i) => node("tuple_item").set("index", *i),
        PathStep::ErrorData(i) => node("error_data").set("index", *i),
        PathStep::EventArg { rule, index } => node("event_arg").set("rule", rule.0).set("index", *index),
    })
}

fn pat(p: &Pat) -> Json {
    arr(&p.steps, |st| match st {
        PatStep::Tag { path: p, ty, tag } => node("tag").set("path", path(p)).set("type", ty.0).set("tag", *tag),
        PatStep::Event { path: p, rule } => node("event").set("path", path(p)).set("rule", rule.0),
        PatStep::Error { path: p, name } => node("error").set("path", path(p)).set("name", name),
        PatStep::Equals { path: p, value } => node("equals").set("path", path(p)).set("value", expr(value)),
        PatStep::Within { path: p, lo, hi, inclusive, by } => node("within")
            .set("path", path(p))
            .set("lo", expr(lo))
            .set("hi", expr(hi))
            .set("inclusive", *inclusive)
            .set("by", by.name()),
        PatStep::Never => node("never"),
        PatStep::Bind { name, path: p, ty } => node("bind").set("name", name).set("path", path(p)).set("ty", lty(ty)),
    })
}

pub fn expr(e: &Expr) -> Object {
    let o = match &e.kind {
        ExprKind::Unit => node("unit"),
        ExprKind::Bool(b) => node("bool").set("value", *b),
        ExprKind::Int(n) => node("int").set("value", *n),
        ExprKind::Float(x) => node("float").set("value", x.to_string()),
        ExprKind::Text(t) => node("text").set("value", t),
        ExprKind::Bytes(b) => node("bytes").set("value", arr(b, |x| i128::from(*x))),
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
        ExprKind::Prim { op, args, fits, divides } => node("prim")
            .set("op", op.name())
            .set("args", arr(args, expr))
            .set_opt("fits", fits.then_some(true))
            .set_opt("divides", divides.then_some(true)),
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
        ExprKind::Fail { name, ty, args } => {
            node("fail").set("name", name).set_opt("type", ty.map(|t| t.0)).set("args", arr(args, expr))
        }
        ExprKind::TryCall(x) => node("try_call").set("value", expr(x)),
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
        ExprKind::Project { value, path: p } => node("project").set("value", expr(value)).set("path", path(p)),
        ExprKind::Cast(x) => node("cast").set("value", expr(x)),
        ExprKind::Emit { event, args } => node("emit").set("event", event.0).set("args", arr(args, opt)),
        ExprKind::Start { task, args } => node("start").set("task", task.0).set("args", arr(args, opt)),
        ExprKind::Step { site, call } => node("step").set("site", *site).set("call", expr(call)),
        ExprKind::Await { site, task, start } => {
            node("await").set("site", *site).set("task", task.0).set("start", expr(start))
        }
        ExprKind::Look { site, value } => node("look").set("site", *site).set("value", expr(value)),
        ExprKind::All { site, branches } => node("all").set("site", *site).set("branches", arr(branches, expr)),
        ExprKind::Race { site, branches, timeout } => node("race")
            .set("site", *site)
            .set("branches", arr(branches, expr))
            .set("timeout", timeout.as_deref().map(expr)),
        ExprKind::Engine { op, args } => node("engine").set("op", op.symbol()).set("args", arr(args, expr)),
        ExprKind::Liveness { trace, here, within, pred } => node("liveness")
            .set("trace", expr(trace))
            .set("here", here.as_deref().map(expr))
            .set("within", within.as_deref().map(expr))
            .set("holds", expr(pred)),
        ExprKind::ToData(x) => node("to_data").set("value", expr(x)),
        ExprKind::FromData { value, to } => node("from_data").set("value", expr(value)).set("to", dty(to)),
        ExprKind::Iter { source, stages, sink: end } => {
            node("iter").set("source", expr(source)).set("stages", arr(stages, stage)).set("sink", sink(end))
        }
    };
    via(o.set("ty", lty(&e.ty)), e.via)
}

/// Why something differs from the source, said only when it does.
fn via(o: Object, v: Via) -> Object {
    o.set_opt("via", (v != Via::default()).then_some(u32::from(v.0)))
}

fn stage(s: &Stage) -> Object {
    let name = match s {
        Stage::Filter(_) => "filter",
        Stage::Map(_) => "map",
        Stage::FlatMap(_) => "flat_map",
        Stage::Take(_) => "take",
    };
    node(name).set("value", expr(s.expr()))
}

fn sink(s: &Sink) -> Object {
    match s {
        Sink::List => node("list"),
        Sink::Set => node("set"),
        Sink::Count => node("count"),
        Sink::Sum => node("sum"),
        Sink::Any(f) => node("any").set("value", expr(f)),
        Sink::All(f) => node("all").set("value", expr(f)),
        Sink::Find(f) => node("find").set("value", expr(f)),
        Sink::Fold { start, f } => node("fold").set("start", expr(start)).set("value", expr(f)),
    }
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
                PlaceStep::ArrayIndex(k) => node("array_index").set("index", expr(k)),
            }),
        )
        .set("ty", lty(&p.ty))
        .set("check", p.check.as_ref().map(dty))
        .set_opt("trusted", p.trusted.then_some(true))
        .set("key", p.key.as_ref().map(dty))
        .set("around", arr(&p.around, |(depth, claim)| Object::new().set("depth", *depth).set("claim", claim.0)))
}

pub fn block(b: &Block) -> Object {
    Object::new().set("ty", lty(&b.ty)).set("stmts", arr(&b.stmts, stmt))
}

fn stmt(st: &Stmt) -> Object {
    via(stmt_kind(&st.kind), st.via)
}

fn stmt_kind(kind: &StmtKind) -> Object {
    match kind {
        StmtKind::Let { name, mutable, ty, check, value } => node("let")
            .set("name", name)
            .set("mutable", *mutable)
            .set("ty", lty(ty))
            .set("check", check.as_ref().map(dty))
            .set("value", expr(value)),
        StmtKind::Assign { place: p, value } => node("assign").set("place", place(p)).set("value", expr(value)),
        StmtKind::Mutate { place: p, op, args, was } => {
            let of = node("mutate").set("place", place(p)).set("op", op.name()).set("args", arr(args, expr));
            of.set("was", was.as_ref().map(|x| x.name.as_str()))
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
        StmtKind::Match { scrutinee, arms } => node("match")
            .set("scrutinee", expr(scrutinee))
            .set("arms", arr(arms, |a| Object::new().set("pattern", pat(&a.pat)).set("body", block(&a.body)))),
        StmtKind::Expect { subject, expect } => {
            node("expect").set("subject", expr(subject)).set("expect", expected(expect))
        }
    }
}

/// A list, said only when something is in it.
fn some<T, J: Into<Json>>(xs: &[T], f: impl Fn(&T) -> J) -> Option<Json> {
    (!xs.is_empty()).then(|| arr(xs, f))
}

fn generic_arg(a: &GenericArg) -> Json {
    match a {
        GenericArg::Ty(t) => lty(t).into(),
        GenericArg::Size(n) => Object::new().set("size", *n).into(),
    }
}

fn info(i: &Info) -> Object {
    let o = Object::new()
        .set("module", i.module.0)
        .set("name", &i.name)
        .set("qualified", &i.qualified)
        .set("pub", i.is_pub)
        .set("why", i.why.as_ref())
        .set_opt("args", some(&i.args, generic_arg))
        .set_opt("place", i.place.as_ref())
        .set_opt("assume", i.assume.as_ref())
        .set_opt("notes", some(&i.notes, note))
        .set_opt("labels", labels(&i.labels));
    via(o, i.via)
}

fn labels(ls: &[LabelKind]) -> Option<Json> {
    some(ls, |l| l.as_str())
}

fn params(ps: &[Param]) -> Json {
    arr(ps, |p| {
        Object::new()
            .set("name", &p.name)
            .set("ty", lty(&p.ty))
            .set("check", dty(&p.check))
            .set("default", opt(&p.default))
            .set_opt("labels", labels(&p.labels))
            .set_opt("trusted", p.trusted.then_some(true))
            .set_opt("owned", p.owned.map(|s| s.0))
    })
}

fn body(b: &Body) -> Object {
    match b {
        Body::Expr(e) => node("expr").set("value", expr(e)),
        Body::Machine(e) => node("machine").set("value", expr(e)),
        Body::Template => node("template"),
        Body::Extern(x) => node("extern")
            .set("lang", &x.lang)
            .set("library", &x.library)
            .set("symbol", &x.symbol)
            .set("effects", &x.effects),
    }
}

fn contracts(cs: &[Contract]) -> Option<Json> {
    some(cs, |c| Object::new().set("cond", expr(&c.cond)).set("text", &c.text))
}

fn olds(os: &[(String, Expr)]) -> Option<Json> {
    some(os, |(name, e)| Object::new().set("name", name).set("value", expr(e)))
}

fn guard(g: &Guard) -> Object {
    let o = Object::new()
        .set("cond", expr(&g.cond))
        .set("error", &g.error.name)
        .set_opt("error_type", g.error.ty.map(|t| t.0))
        .set_opt("data", some(&g.error.args, expr))
        .set_opt("kind", (g.kind != GuardKind::Guard).then(|| g.kind.as_str()));
    via(o, g.via)
}

fn copy_of(c: &CopyOf) -> Object {
    let view = |(state, seen): &(StateId, FnId)| Object::new().set("state", state.0).set("seen", seen.0);
    Object::new().set("fn", c.func.0).set("asks", c.asks.0).set("views", arr(&c.views, view))
}

fn budget(b: &Budget) -> Option<Object> {
    let within = b.within.map(|w| {
        let over = match w.over {
            Over::Report => "report",
            Over::Stop => "stop",
            Over::Refuse => "refuse",
        };
        Object::new().set("limit", w.limit).set("per", w.per).set("over", over)
    });
    let any = within.is_some() || b.no_alloc;
    any.then(|| Object::new().set_opt("within", within).set_opt("no_alloc", b.no_alloc.then_some(true)))
}

fn task(t: &Task) -> Object {
    let retry = |r: &Retry| {
        let backoff = match r.backoff {
            Backoff::None => node("none"),
            Backoff::Fixed(d) => node("fixed").set("wait", d),
            Backoff::Exponential => node("exponential"),
        };
        let exhausted =
            r.exhausted.as_ref().map(|x| Object::new().set("rule", x.rule.0).set("args", arr(&x.args, |i| *i)));
        Object::new().set("tries", r.tries).set("on", r.on.as_ref()).set("backoff", backoff).set("exhausted", exhausted)
    };
    Object::new().set("retry", arr(&t.retry, retry))
}

fn event(e: &Event) -> Object {
    let listener = |l: &Listener| Object::new().set("rule", l.rule.0).set("args", arr(&l.args, |a| *a));
    Object::new()
        .set("info", info(&e.info))
        .set("params", params(&e.params))
        .set("listeners", arr(&e.listeners, listener))
}

fn rows(r: &Rows) -> Object {
    let what = |ops: RowOps| {
        let writes = [RowOp::Create, RowOp::Update, RowOp::Remove].into_iter().filter(move |op| ops.allows(*op));
        ops.read.then_some("read").into_iter().chain(writes.map(RowOp::as_str)).collect::<Json>()
    };
    Object::new().set("state", r.state.0).set(
        "grants",
        arr(&r.grants, |g| {
            let of = match g.who {
                Who::Field(i) => Object::new().set("field", i),
                Who::Subject(s) => Object::new().set("fn", s.f.0).set("takes_row", s.takes_row),
            };
            of.set("may", what(g.ops))
        }),
    )
}

fn flow(f: &Flow) -> Object {
    let edge = |e: &Edge| {
        Object::new()
            .set("from", e.from)
            .set("to", e.to)
            .set("via", e.via.map(|r| r.0))
            .set("by", e.by.map(|s| Object::new().set("fn", s.f.0).set("takes_row", s.takes_row)))
            .set("after", e.after)
    };
    Object::new()
        .set("info", info(&f.info))
        .set("records", arr(&f.records, |t| t.0))
        .set("field", f.field)
        .set("edges", arr(&f.edges, edge))
}

fn kernel(k: &Kernel) -> Object {
    let wait = |w: &Wait| {
        Object::new().set("event", w.event.map(|e| e.0)).set("rule", w.rule.0).set("given", arr(&w.given, |g| *g))
    };
    let fall = |f: &Fall| match f {
        Fall::Timer(i) => node("timer").set("timer", *i),
        Fall::Deadline(rule) => node("deadline").set("rule", rule.0),
        Fall::Wake(i) => node("wake").set("runs", *i),
    };
    let runs = |t: &TaskRuns| {
        Object::new()
            .set("task", t.task.0)
            .set("runs", t.runs.0)
            .set_opt("live", t.live.map(|s| s.0))
            .set_opt("indexed", t.indexed.map(|r| r.0))
            .set_opt("dropped", t.dropped.map(|r| r.0))
            .set("start", t.start.0)
            .set("began", t.began.0)
            .set("noted", t.noted.0)
            .set("note", t.note.0)
            .set("wake", t.wake.0)
            .set("well", t.well.0)
            .set("failed", t.failed.0)
            .set_opt("facts", t.facts.map(|f| f.0))
            .set_opt("called", t.called.map(|c| Object::new().set("waits", c.waits.0).set("ended", c.ended.0)))
            .set_opt("hold", t.hold.map(|h| h.0))
            .set("asks", t.asks.map(|a| Object::new().set("said", a.said.0).set("sleep", a.sleep.map(|r| r.0))))
    };
    let since = |s: &Since| Object::new().set("state", s.state.0).set("since", s.since.0).set("stays", s.stays.0);
    Object::new()
        .set("now", k.now.0)
        .set("counters", k.counters.0)
        .set("queue", k.queue.0)
        .set("item", k.item.0)
        .set("waits", arr(&k.waits, wait))
        .set("ready", k.ready.0)
        .set("who", k.who.0)
        .set("unfinished", k.unfinished.0)
        .set("take", k.take.0)
        .set("due", k.due.0)
        .set("sites", arr(&k.sites, |(r, n)| Object::new().set("task", r.0).set("number", *n)))
        .set("falls", arr(&k.falls, fall))
        .set(
            "timers",
            arr(&k.timers, |t| {
                Object::new()
                    .set("rule", t.rule.0)
                    .set("name", &t.name)
                    .set("fired", t.fired.0)
                    .set_opt("timeless", t.timeless.then_some(true))
            }),
        )
        .set("set", k.set.0)
        .set("runs", arr(&k.runs, runs))
        .set("entry", k.entry.0)
        .set("since", arr(&k.since, since))
        .set_opt(
            "index",
            k.index.as_ref().map(|i| {
                let index = Object::new().set("states", arr(&i.states, |s| s.0)).set("again", i.again.0);
                index.set_opt("came", i.came.map(|r| r.0))
            }),
        )
}

fn automaton(a: &Automaton) -> Object {
    let class = |(first, last, class): &(u32, u32, u16)| {
        Json::from(vec![Json::from(*first), (*last).into(), u32::from(*class).into()])
    };
    Object::new()
        .set("classes", arr(&a.classes, class))
        .set("next", arr(&a.next, |row| arr(row, |s| u32::from(*s))))
        .set("accept", arr(&a.accept, |x| *x))
}

fn texts(t: &Fitting) -> Object {
    Object::new().set("table", automaton(&t.table)).set("least", t.least).set("most", t.most)
}

fn kind_use(lir: &Lir, k: &KindUse) -> Object {
    Object::new()
        .set("library", &k.library)
        .set("kind", &k.kind)
        .set("name", &k.name)
        .set("notes", arr(&k.notes, note))
        .set("decls", arr(&k.decls, |(role, d)| Object::new().set("role", role).set("decl", named(lir, *d))))
}

/// A declaration by its table and its place there.
fn named(lir: &Lir, d: Named) -> Object {
    let (kind, id, info) = match d {
        Named::Rule(r) => ("rule", r.0, &lir.rule(r).info),
        Named::Fn(f) => ("fn", f.0, &lir.func(f).info),
        Named::Type(t) => ("type", t.0, &lir.ty(t).info),
        Named::Const(c) => ("const", c.0, &lir.constant(c).info),
        Named::State(s) => ("state", s.0, &lir.state(s).info),
        Named::Event(e) => ("event", e.0, &lir.event(e).info),
        Named::Flow(f) => ("flow", f.0, &lir.flow(f).info),
    };
    node(kind).set("id", id).set("qualified", &info.qualified)
}

fn note_value(v: &NoteValue) -> Object {
    match v {
        NoteValue::Int(i) => node("int").set("value", *i),
        NoteValue::Text(t) => node("text").set("value", t),
        NoteValue::Quantity { value, unit } => node("quantity").set("value", *value).set("unit", unit),
        NoteValue::Variant { name, args } => node("variant").set("name", name).set("args", note_args(args)),
        NoteValue::Bool(b) => node("bool").set("value", *b),
        NoteValue::Name(n) => node("name").set("value", n),
        NoteValue::List(xs) => node("list").set("items", arr(xs, note_value)),
        NoteValue::Expr(e) => node("expr").set("value", expr(e)),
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
            .set_opt("labels", labels(&f.labels))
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
            arr(&m.params, |p| Object::new().set("name", &p.name).set("decls", arr(&p.decls, |d| named(lir, *d)))),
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
                            Body::Expr(_) | Body::Machine(_) | Body::Template => None,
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
                    TypeDef::Template => node("template"),
                };
                Object::new()
                    .set("info", info(&t.info))
                    .set("builtin", t.builtin)
                    .set("recursive", t.recursive)
                    .set("layout", t.layout.as_ref().map(layout))
                    .set("view_of", t.view_of.map(|of| of.0))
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
                    .set_opt("texts", c.texts.as_ref().map(texts))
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
                    .set_opt(
                        "role",
                        match st.role {
                            StateRole::Program => None,
                            StateRole::Kernel => Some(node("kernel")),
                            StateRole::Device => Some(node("device")),
                            StateRole::Ledger(t) => Some(node("ledger").set("type", t.0)),
                        },
                    )
                    .set_opt(
                        "level",
                        st.level.map(|l| match l {
                            Level::Eventual => "eventual",
                            Level::Causal => "causal",
                            Level::Linear => "linear",
                        }),
                    )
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
                    .set_opt("result_trusted", f.result_trusted.then_some(true))
                    .set("uses", &f.uses)
                    .set("body", body(&f.body))
                    .set_opt("guards", some(&f.guards, guard))
                    .set_opt("pre", contracts(&f.pre))
                    .set_opt("post", contracts(&f.post))
                    .set_opt("olds", olds(&f.olds))
                    .set_opt("budget", budget(&f.budget))
                    .set_opt("memo", f.memo)
                    .set_opt("triggers", some(&f.triggers, note))
                    .set_opt("copy_of", f.copy_of.as_ref().map(copy_of))
                    .set_opt("view_of", f.view_of.map(|s| s.0))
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
                    .set_opt("result_trusted", r.result_trusted.then_some(true))
                    .set("guards", arr(&r.guards, guard))
                    .set("uses", &r.uses)
                    .set("triggers", arr(&r.triggers, note))
                    .set("body", body(&r.body))
                    .set_opt("task", r.task.as_ref().map(task))
                    .set_opt("replay", r.replay.as_ref().map(|x| expr(&x.key)))
                    .set_opt("pre", contracts(&r.pre))
                    .set_opt("post", contracts(&r.post))
                    .set_opt("olds", olds(&r.olds))
                    .set_opt("budget", budget(&r.budget))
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
                    .set("given", arr(&t.given, given))
                    .set("body", block(&t.body))
                    .set("mentions", mentions(&t.mentions))
            }),
        )
        .set(
            "laws",
            arr(&lir.laws, |l| {
                Object::new()
                    .set("info", info(&l.info))
                    .set("params", params(&l.params))
                    .set("trace", l.trace.and_then(|i| i128::try_from(i).ok()))
                    .set("traced", rules(&l.traced))
                    .set("start_rules", rules(&l.start_rules))
                    .set("whole_decides", l.whole_decides)
                    .set("starts_under", arr(&l.starts_under, |l| l.0))
                    .set("binds_stored", l.binds_stored)
                    .set("body", expr(&l.body))
                    .set_opt("beside", l.beside.and_then(|i| i128::try_from(i).ok()))
                    .set_opt("given", some(&l.given, given))
                    .set_opt("fires", some(&l.fires, |r| r.0))
                    .set_opt("caused", (l.caused != l.traced).then(|| rules(&l.caused)))
                    .set_opt("deadlines", some(&l.deadlines, |(f, e)| Object::new().set("flow", f.0).set("edge", *e)))
                    .set_opt("crash", l.crash.then_some(true))
                    .set_opt("calls_out", some(&l.calls_out, |r| r.0))
                    .set_opt("timed", l.timed.then_some(true))
                    .set_opt("things", some(&l.things, thing))
                    .set_opt("horizon", l.horizon)
                    .set_opt("ahead", l.ahead.then_some(true))
                    .set_opt("prompt", l.prompt.then_some(true))
                    .set("mentions", mentions(&l.mentions))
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
        .set_opt(
            "devices",
            some(&lir.devices, |d| {
                Object::new()
                    .set("registers", d.registers.0)
                    .set("writes", d.writes.0)
                    .set("readable", d.readable.clone())
            }),
        )
        .set_opt("events", some(&lir.events, event))
        .set_opt("flows", some(&lir.flows, flow))
        .set_opt("rows", some(&lir.rows, rows))
        .set_opt("queries", some(&lir.queries, |f| f.0))
        .set_opt("kernel", lir.kernel.as_ref().map(kernel))
        .set_opt("durations", some(&lir.durations, |d| *d))
        .set_opt("patterns", some(&lir.patterns, |p| automaton(&p.automaton).set("text", &p.text)))
        .set_opt("kinds", some(&lir.kinds, |k| kind_use(lir, k)))
        .set_opt(
            "vias",
            (lir.vias.len() > 1).then(|| arr(&lir.vias, |names| names.iter().map(String::as_str).collect::<Json>())),
        )
}

/// What a test or the traces of a law start from.
fn given(g: &Given) -> Object {
    match g {
        Given::Place { place: p, value } => match p.whole_state() {
            Some(state) => node("state").set("state", state.0).set("value", expr(value)),
            None => node("place").set("place", place(p)).set("value", expr(value)),
        },
        Given::Do(call) => node("do").set("call", expr(call)),
        Given::Install { pretend, args } => node("install").set("pretend", pretend.0).set("args", arr(args, opt)),
        Given::Test(id) => node("test").set("test", id.0),
        Given::Join { test, takes, call } => node("join")
            .set("test", test.0)
            .set("takes", arr(takes, |(n, s)| node("take").set("name", n.as_str()).set("state", s.0)))
            .set("call", expr(call)),
    }
}
