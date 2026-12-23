//! The condition of an `assert`: judged as any other, and what made it false is kept. The engine's `eval/judge.rs` says
//! the same of the same program.

use super::machine::{Env, Halted, Machine, mismatch};
use super::value::Value;
use crate::node::{Expr, ExprKind, Logic};
use crate::prim::Prim;
use spec_lang_diag::{Seen, Was};
use spec_lang_syntax::Span;

/// A value and what in the source it is of.
type Told<'l> = (Span, Value<'l>);

impl<'l> Machine<'l> {
    /// Whether `e` holds. When that is as `told`, what made it so is added to `seen`.
    pub(super) fn judge(
        &mut self,
        env: &mut Env<'l>,
        e: &'l Expr,
        told: bool,
        seen: &mut Vec<Seen<Told<'l>>>,
    ) -> Halted<'l, bool> {
        let before = seen.len();
        self.tick(e.span)?;
        let holds = self.nest(Some(e.span), |m| m.judge_kind(env, e, told, seen))?;
        if holds != told {
            seen.truncate(before);
        } else if seen.len() == before {
            seen.push(Seen { part: e.span, was: Was::Held(holds) });
        }
        Ok(holds)
    }

    fn judge_kind(
        &mut self,
        env: &mut Env<'l>,
        e: &'l Expr,
        told: bool,
        seen: &mut Vec<Seen<Told<'l>>>,
    ) -> Halted<'l, bool> {
        let v = match &e.kind {
            ExprKind::Prim { op: Prim::Not, args, .. } if args.len() == 1 => {
                return Ok(!self.judge(env, &args[0], !told, seen)?);
            }
            ExprKind::Logic { op, left, right } => {
                // `a implies b` is `not a or b`.
                let mut denied = *op == Logic::Implies;
                return self.logic(env, *op, left, right, |m, env, x| {
                    let told = told != std::mem::take(&mut denied);
                    m.judge(env, x, told, seen)
                });
            }
            ExprKind::Compare { first, links } => {
                return self.compare(env, first, links, |op, left, right, holds| {
                    if holds == told
                        && let Some(sign) = op.sign()
                    {
                        let [left, right] = [left, right].map(|(at, v)| (at, v.clone()));
                        let was = Was::Compared { left, sign, right };
                        seen.push(Seen { part: e.span, was });
                    }
                });
            }
            ExprKind::Is { value, pat } => {
                let v = self.eval(env, value)?;
                let holds = self.is(env, &v, pat)?;
                if holds == told {
                    seen.push(Seen { part: e.span, was: Was::LookedAt((value.span, v)) });
                }
                return Ok(holds);
            }
            ExprKind::Prim { op: op @ (Prim::ListAll | Prim::ListAny), args, .. } => {
                let from = args.first().map_or(e.span, |a| a.span);
                let args = self.eval_all(env, args)?;
                let items = args.first().cloned();
                let v = self.apply_prim(*op, args, e.span)?;
                // Where they come out the other way, they went through all items.
                let stopped = v == Value::Bool(*op == Prim::ListAny);
                if stopped
                    && let Some(Value::List(xs)) = items
                    && let Some(item) = xs.get(self.stopped)
                {
                    let was = Was::Item { item: (from, item.clone()), holds: *op == Prim::ListAny };
                    seen.push(Seen { part: e.span, was });
                }
                v
            }
            _ => self.eval_kind(env, e)?,
        };
        match v {
            Value::Bool(holds) => Ok(holds),
            _ => Err(mismatch(e.span, "a condition is a Bool")),
        }
    }
}
