//! `t.eventually(p)` and `t.within(d, p)`: what a law asks of the world from a step or a state of its trace on. Which one
//! is said by where it is written: the innermost function or loop over `t.steps` or `t.states`.

use crate::error::IrError;
use crate::expr::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R, Visit};
use crate::lower::expr::call::{slots_of, written};
use crate::name::Name;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// What gives some of the items of a list, or all of them in another order.
const SAME_ITEMS: [&str; 5] = ["drop", "filter", "reversed", "sort", "take"];

/// Whether a member of this name takes a function of a world, where it is one of a trace.
pub(super) fn is_live(name: &str) -> bool {
    matches!(name, "eventually" | "within")
}

impl Lowerer {
    /// `recv.name(args)` with a trace before the dot; `None` where `recv` is none.
    pub(super) fn liveness(
        &mut self,
        cx: &mut Cx,
        recv: &ast::Expr,
        name: &ast::Ident,
        args: &[ast::Arg],
        span: Span,
    ) -> Option<R<Expr>> {
        let trace = recv.as_name().filter(|_| is_trace(cx, recv))?;
        is_live(&name.name).then(|| self.lower_liveness(cx, trace, name, args, span))
    }

    fn lower_liveness(
        &mut self,
        cx: &mut Cx,
        trace: &str,
        name: &ast::Ident,
        args: &[ast::Arg],
        span: Span,
    ) -> R<Expr> {
        if cx.body != BodyKind::Law {
            let what =
                format!("nothing says from which step on `t.{}` is asked: it stands in the text of a law", name.name);
            return Err(IrError::error("E-OPEN", span, what)
                .with_note("in a `fn` it would be from the start, whatever step the law stands at"));
        }
        let here = match cx.visits.last() {
            None => None,
            Some(Visit::Here(name)) => Some(cx.called(name, span)),
            Some(Visit::Made) => {
                let what =
                    format!("nothing says from which step on `t.{}` is asked: this goes over no steps", name.name);
                return Err(IrError::error("E-OPEN", span, what).with_note(format!(
                    "go over the steps themselves: `t.steps.all(s => .. implies t.{}(..))`",
                    name.name
                )));
            }
        };
        let names: &[&str] = if name.name == "within" { &["d", "p"] } else { &["p"] };
        let slots = slots_of(names, written(args))?;
        let of = |i: usize| slots.iter().position(|slot| *slot == i).and_then(|at| args.get(at));
        let missing = || {
            let form = if names.len() == 2 { "t.within(d, w => ..)" } else { "t.eventually(w => ..)" };
            IrError::error("E-TYPE-ARITY", span, format!("`{form}` takes {} arguments", names.len()))
        };
        let within = match names {
            [_, _] => Some(Box::new(self.lower_expr(cx, &of(0).ok_or_else(missing)?.value)?)),
            _ => None,
        };
        let pred = &of(names.len() - 1).ok_or_else(missing)?.value;
        cx.runs_the_next_lambda();
        let pred = if self.mentions_it(pred) { self.implicit_lambda(cx, pred)? } else { self.lower_expr(cx, pred)? };
        Ok(Expr::new(ExprKind::Liveness { trace: cx.called(trace, span), here, within, pred: Box::new(pred) }, span))
    }

    /// What the function `f` takes that a member of `recv` calls for its items; `None` where they are nothing of a
    /// trace.
    pub(super) fn visit(&self, cx: &Cx, recv: &ast::Expr, f: &ast::Expr) -> Option<Visit> {
        let names = match &f.kind {
            AK::Lambda(params, _) => params.as_name(),
            _ => Some("it"),
        };
        visited(cx, recv).map(|of_it| names.filter(|_| of_it).map_or(Visit::Made, |n| Visit::Here(Name::new(n))))
    }
}

/// What a loop over `items` takes, by the name of its variable.
pub(crate) fn looped(cx: &Cx, items: &ast::Expr, var: &str) -> Option<Visit> {
    visited(cx, items).map(|of_it| if of_it { Visit::Here(Name::new(var)) } else { Visit::Made })
}

/// Whether the items of `e` are steps or states of the trace, or something else that is made of it; `None` where it does
/// not mention the trace.
fn visited(cx: &Cx, e: &ast::Expr) -> Option<bool> {
    match &e.kind {
        AK::Field(recv, part) if matches!(part.name.as_str(), "steps" | "states") && is_trace(cx, recv) => Some(true),
        AK::Field(recv, _) => visited(cx, recv).map(|_| false),
        AK::Call(callee, args) => {
            let of_args = || args.iter().find_map(|a| visited(cx, &a.value)).map(|_| false);
            match &callee.kind {
                AK::Field(recv, m) if SAME_ITEMS.contains(&m.name.as_str()) => visited(cx, recv).or_else(of_args),
                AK::Field(recv, _) => visited(cx, recv).map(|_| false).or_else(of_args),
                _ => of_args(),
            }
        }
        AK::Name(_) => is_trace(cx, e).then_some(false),
        AK::Index(x, args) => {
            let all = std::iter::once(&**x).chain(args.iter().map(|a| &a.value));
            all.filter_map(|x| visited(cx, x)).next().map(|_| false)
        }
        AK::Group { args, .. } | AK::List(args) => args.iter().find_map(|a| visited(cx, &a.value)).map(|_| false),
        AK::Unary(_, x) | AK::Sup(x, _) | AK::Fail(x) => visited(cx, x).map(|_| false),
        AK::Binary(_, a, b) | AK::Arrow(a, b) | AK::Else(a, b) => {
            visited(cx, a).or_else(|| visited(cx, b)).map(|_| false)
        }
        AK::Compare(a, rest) => visited(cx, a).or_else(|| rest.iter().find_map(|(_, x)| visited(cx, x))).map(|_| false),
        AK::Cond(a, b, c) => [a, b, c].into_iter().find_map(|x| visited(cx, x)).map(|_| false),
        AK::Lambda(..) | AK::Num(_) | AK::Bool(_) | AK::Hole(_) | AK::Text(_) => None,
    }
}

/// Whether `e` is the name of a trace.
fn is_trace(cx: &Cx, e: &ast::Expr) -> bool {
    e.as_name().and_then(|n| cx.local(n, e.span)).is_some_and(|l| matches!(l.ty, Some(Ty::Trace(_))))
}
