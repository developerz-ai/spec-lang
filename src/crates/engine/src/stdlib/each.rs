//! Methods that ask a function of one item after another: `xs.all(x => x > 0)`.
//!
//! Such a function is mostly written where it is asked, and nobody else ever has it. Then no value is made of it: its
//! body runs among the locals that are there ([`Interp::each`]). It could not be told from one that was made and called,
//! in what it gives, in steps and in depth.

use super::seq::Seq;
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::eval::{Env, Flow, runtime, too_large};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::{Arg, Expr, ExprKind, LambdaBody, LambdaId, PlaceRoot, Program, Stmt, StmtKind};
use spec_lang_syntax::Span;
use spec_lang_world::room;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What becomes of what the function gives.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Filter,
    Map,
    FlatMap,
    All,
    Any,
    Find,
    Position,
    Min,
    Max,
    GroupBy,
    Sum,
}

impl Way {
    pub(crate) fn of(method: &str) -> Option<Way> {
        Some(match method {
            "filter" => Way::Filter,
            "map" => Way::Map,
            "flat_map" => Way::FlatMap,
            "all" => Way::All,
            "any" => Way::Any,
            "find" => Way::Find,
            "position" => Way::Position,
            "min" => Way::Min,
            "max" => Way::Max,
            "group_by" => Way::GroupBy,
            "sum" => Way::Sum,
            _ => return None,
        })
    }
}

impl<'p> Interp<'p> {
    /// `call`, a method called `name` of `of`, whose one argument is a function that is written there. `None` of any
    /// other: then nothing has run, and the arguments are still to be evaluated.
    pub(crate) fn each(
        &mut self,
        env: &mut Env,
        of: &Value,
        name: &str,
        args: &[Arg],
        call: &Expr,
    ) -> Option<Halted<Value>> {
        let [Arg { name: None, value, .. }] = args else { return None };
        let ExprKind::Lambda(id) = value.kind else { return None };
        let way = Way::of(name)?;
        if !self.runs_in_place(id) {
            return None;
        }
        let made = match of {
            Value::List(xs) | Value::Array(xs) => {
                self.in_place(env, id, value.span, |it, f| it.of_each(Seq::List, xs.iter().cloned(), way, call, f))
            }
            Value::Set(xs) => {
                self.in_place(env, id, value.span, |it, f| it.of_each(Seq::Set, xs.iter().cloned(), way, call, f))
            }
            Value::Map(m) if way == Way::Filter => {
                self.in_place(env, id, value.span, |it, f| it.of_each(Seq::List, m.values().cloned(), way, call, f))
            }
            Value::Range(_) => self.in_place(env, id, value.span, |it, f| {
                let items = it.items(of.clone(), call.span)?;
                it.of_each(Seq::Range, items, way, call, f)
            }),
            _ => return None,
        };
        Some(made)
    }

    /// `run`, given the function `id` as something to call. It takes the step that making a value of it takes.
    fn in_place<T>(
        &mut self,
        env: &mut Env,
        id: LambdaId,
        at: Span,
        run: impl FnOnce(&mut Self, &mut dyn FnMut(&mut Self, Value) -> Halted<Value>) -> Halted<T>,
    ) -> Halted<T> {
        self.tick(at)?;
        self.nest(Some(at), |_| Ok(()))?;
        let lambda = self.prog.lambda(id);
        let &[param] = &lambda.params[..] else { return Err(runtime(at, "a function of one parameter")) };
        let mark = env.mark();
        run(self, &mut |it, x| {
            env.push(param, x);
            let gave = match &lambda.body {
                LambdaBody::Expr(body) => it.eval(env, body),
                LambdaBody::Block(body) => it.exec_block(env, body).map(|flow| match flow {
                    Flow::Return(v) => v,
                    Flow::Normal => Value::Unit,
                }),
            };
            env.truncate(mark);
            gave
        })
    }

    /// Whether the body of a function of one parameter can run among the locals of where it is written.
    fn runs_in_place(&self, id: LambdaId) -> bool {
        *self.runs_in_place[id.index()].get_or_init(|| {
            let lambda = self.prog.lambda(id);
            lambda.params.len() == 1 && !writes_locals(self.prog, &lambda.body)
        })
    }

    /// What `way` makes of `items`, `f` being asked of each. `call` is where that is written.
    pub(crate) fn of_each(
        &mut self,
        kind: Seq,
        items: impl ExactSizeIterator<Item = Value>,
        way: Way,
        call: &Expr,
        f: &mut dyn FnMut(&mut Self, Value) -> Halted<Value>,
    ) -> Halted<Value> {
        let span = call.span;
        match way {
            Way::Filter => {
                let mut out = Vec::new();
                for x in items {
                    let holds = f(self, x.clone())?;
                    if self.truth(holds, span)? {
                        out.push(x);
                    }
                }
                Ok(self.rebuild(kind, out))
            }
            Way::Map => {
                let mut out = Vec::with_capacity(items.len());
                for x in items {
                    out.push(f(self, x)?);
                }
                Ok(self.rebuild(kind, out))
            }
            Way::FlatMap => {
                let mut out = Vec::new();
                for x in items {
                    match f(self, x)? {
                        Value::List(ys) => {
                            room::cost(out.len() + ys.len(), false).map_err(|why| too_large(span, why))?;
                            out.extend(ys.iter().cloned());
                        }
                        other => {
                            return Err(Diag::error(
                                "E-TYPE-MISMATCH",
                                span,
                                "`flat_map` needs a function giving a List",
                            )
                            .with_expected("List", show(self.prog, &other))
                            .into());
                        }
                    }
                }
                Ok(Value::list(out))
            }
            Way::All | Way::Any => {
                let want = way == Way::Any;
                for (i, x) in items.enumerate() {
                    let holds = f(self, x)?;
                    if self.truth(holds, span)? == want {
                        self.stopped = i;
                        return Ok(Value::Bool(want));
                    }
                }
                Ok(Value::Bool(!want))
            }
            Way::Find | Way::Position => {
                for (i, x) in items.enumerate() {
                    let holds = f(self, x.clone())?;
                    if self.truth(holds, span)? {
                        return Ok(self.option(Some(if way == Way::Find { x } else { Value::Int(i as i128) })));
                    }
                }
                Ok(self.option(None))
            }
            Way::Min | Way::Max => {
                let mut best: Option<(Value, Value)> = None;
                for x in items {
                    let k = f(self, x.clone())?;
                    let is_better = |of: &Value| if way == Way::Min { k < *of } else { k > *of };
                    if best.as_ref().is_none_or(|(of, _)| is_better(of)) {
                        best = Some((k, x));
                    }
                }
                best.map(|(_, x)| x).ok_or_else(Halt::missing)
            }
            Way::GroupBy => {
                let mut groups: BTreeMap<Value, Vec<Value>> = BTreeMap::new();
                for x in items {
                    let k = f(self, x.clone())?;
                    self.need_comparable(&k, span)?;
                    groups.entry(k).or_default().push(x);
                }
                Ok(Value::Map(Rc::new(groups.into_iter().map(|(k, v)| (k, Value::list(v))).collect())))
            }
            Way::Sum => self.sum(items, call, f),
        }
    }
}

/// Whether running `body` can change a local. A function that was made changes a copy of what it saw, each call its own.
pub(crate) fn writes_locals(p: &Program, body: &LambdaBody) -> bool {
    let is_local = |root: &PlaceRoot| matches!(root, PlaceRoot::Local { .. });
    let mut found = false;
    let mut stmt = |s: &Stmt| {
        found |= match &s.kind {
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
                is_local(&place.root)
            }
            _ => false,
        };
    };
    match body {
        LambdaBody::Expr(e) => walk_stmts_in_expr(p, e, &mut stmt),
        LambdaBody::Block(b) => walk_stmts_in_block(p, b, &mut stmt),
    }
    let mut expr = |e: &Expr| {
        found |= match &e.kind {
            ExprKind::Borrow { mutable: true, place } | ExprKind::Atomic { place, .. } => is_local(&place.root),
            _ => false,
        };
    };
    match body {
        LambdaBody::Expr(e) => walk_expr(p, e, &mut expr),
        LambdaBody::Block(b) => walk_block(p, b, &mut expr),
    }
    found
}
