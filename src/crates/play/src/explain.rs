//! Why a law is false on a trace: follow the part that is false down to one
//! claim, and say what its sides came to.
//!
//! `t.steps.all(s => s.reply.is(Ok(_)) implies s.after.n == s.before.n)` is
//! false because at call 2, where `s.reply.is(Ok(_))` holds, `s.after.n` is 3
//! and `s.before.n` is 2.

use crate::shape::{arr, count, place};
use spec_lang_diag::JsonWriter as Json;
use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Interp, Trace, Value};
use spec_lang_ir::*;

/// What was found on the way down.
#[derive(Default)]
struct Path<'e> {
    /// The elements an `all` failed at, outermost first.
    at: Vec<Json>,
    /// Left sides of `implies`, which hold.
    given: Vec<&'e Expr>,
}

/// The trace the law is false on, and how many calls led to it.
struct Whole {
    trace: Trace,
    lead: usize,
}

/// `{at: [{name, step | world | value}], given: [text], claim, place, sides: [{text, value?}]}`,
/// or `None` when the law is not false on `trace`. `lead` calls came before the trace: calls are
/// counted from the first one.
pub fn why<'p>(
    it: &mut Interp<'p>,
    law: &'p LawDecl,
    trace: Trace,
    others: &[(String, Value)],
    lead: usize,
) -> Option<Json> {
    let trace = Whole { trace, lead };
    let mut env = Env::default();
    for p in &law.params {
        let v = match others.iter().find(|(name, _)| *name == p.name) {
            Some((_, v)) => v.clone(),
            None => Value::Trace(std::rc::Rc::new(trace.trace.clone())),
        };
        env.push(&p.name, v);
    }
    let mut path = Path::default();
    let (claim, mut env) = innermost(it, &trace, env, &law.body, &mut path)?;
    let p = it.prog;
    let side = |e: &Expr| {
        let v = it.eval_in(&mut env, e).ok().filter(|v| !matches!(v, Value::World(_) | Value::Func(_)));
        Json::obj().set("text", Json::str(p.snippet(e.span))).set_opt("value", v.map(|v| Json::str(show(p, &v))))
    };
    let sides = arr(sides(claim), side);
    Some(
        Json::obj()
            .set("at", Json::Arr(path.at))
            .set("given", arr(path.given, |e| Json::str(p.snippet(e.span))))
            .set("claim", Json::str(p.snippet(claim.span)))
            .set("place", place(&p.sources, claim.span))
            .set("sides", sides),
    )
}

/// The smallest part of `e` that is false and whose falsity makes `e` false, with the locals it sees.
fn innermost<'e>(
    it: &mut Interp<'e>,
    trace: &Whole,
    mut env: Env,
    e: &'e Expr,
    path: &mut Path<'e>,
) -> Option<(&'e Expr, Env)> {
    if it.eval_in(&mut env, e).ok()? != Value::Bool(false) {
        return None;
    }
    match &e.kind {
        ExprKind::Binary(BinOp::And, l, r) => match innermost(it, trace, env.clone(), l, path) {
            Some(found) => Some(found),
            None => innermost(it, trace, env, r, path),
        },
        ExprKind::Binary(BinOp::Implies, l, r) => {
            path.given.push(l);
            innermost(it, trace, env, r, path)
        }
        ExprKind::Method { recv, name, args } if name == "all" => {
            let element = failing(it, trace, &mut env, recv, args);
            match element {
                Some((body, found)) => {
                    path.at.push(found);
                    innermost(it, trace, env, body, path)
                }
                None => Some((e, env)),
            }
        }
        _ => Some((e, env)),
    }
}

/// The first element of `recv` that the argument of `all` is false on: binds
/// it in `env`, and gives the argument's body and [`element`].
fn failing<'e>(
    it: &mut Interp<'e>,
    trace: &Whole,
    env: &mut Env,
    recv: &'e Expr,
    args: &'e [Arg],
) -> Option<(&'e Expr, Json)> {
    let [Arg { value: Expr { kind: ExprKind::Lambda(id), .. }, .. }] = args else { return None };
    let lambda = it.prog.lambda(*id);
    let (LambdaBody::Expr(body), [name]) = (&lambda.body, lambda.params.as_slice()) else { return None };
    let elements: Vec<Value> = match it.eval_in(env, recv).ok()? {
        Value::List(xs) => xs.to_vec(),
        Value::Set(xs) => xs.iter().cloned().collect(),
        _ => return None,
    };
    for x in elements {
        let mut inner = env.clone();
        inner.push(name, x.clone());
        if it.eval_in(&mut inner, body).ok()? == Value::Bool(false) {
            *env = inner;
            return Some((body, element(it.prog, trace, name, &x)));
        }
    }
    None
}

/// The element an `all` failed at, by the name it has there: the call a step
/// is of, the call a world is after (0: the start), or a value as source.
fn element(p: &Program, whole: &Whole, name: &str, x: &Value) -> Json {
    let at = |xs: &[Value]| xs.iter().position(|y| y == x).unwrap_or(0) + whole.lead;
    let (is, v) = match x {
        Value::Step(_) => ("step", count(at(&whole.trace.steps) + 1)),
        Value::World(_) => ("world", count(at(&whole.trace.states))),
        _ => ("value", Json::str(show(p, x))),
    };
    Json::obj().set("name", Json::str(name)).set(is, v)
}

/// The parts of a claim whose values say why it is false.
fn sides(claim: &Expr) -> Vec<&Expr> {
    match &claim.kind {
        ExprKind::Compare(first, rest) => std::iter::once(&**first).chain(rest.iter().map(|(_, e)| e)).collect(),
        ExprKind::Binary(BinOp::Or, l, r) => vec![l, r],
        ExprKind::Is { value, .. } => vec![value],
        ExprKind::Method { recv, .. } => vec![recv],
        ExprKind::Unary(UnOp::Not, x) => sides(x),
        _ => Vec::new(),
    }
}
