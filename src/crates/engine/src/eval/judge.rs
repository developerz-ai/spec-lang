//! The condition of an `assert`: judged as any other, and what made it false is kept.

use super::Env;
use crate::error::Halted;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::{Seen, Was};
use spec_lang_ir::{BinOp, CmpOp, Expr, ExprKind, UnOp};
use spec_lang_syntax::Span;

/// A value and what in the source it is of.
pub(super) type Told = (Span, Value);

impl Interp<'_> {
    /// Whether `e` holds. When that is as `told`, what made it so is added to `seen`.
    pub(super) fn judge(&mut self, env: &mut Env, e: &Expr, told: bool, seen: &mut Vec<Seen<Told>>) -> Halted<bool> {
        let before = seen.len();
        self.tick(e.span)?;
        let holds = self.nest(Some(e.span), |it| it.judge_kind(env, e, told, seen))?;
        if holds != told {
            seen.truncate(before);
        } else if seen.len() == before {
            seen.push(Seen { part: e.span, was: Was::Held(holds) });
        }
        Ok(holds)
    }

    fn judge_kind(&mut self, env: &mut Env, e: &Expr, told: bool, seen: &mut Vec<Seen<Told>>) -> Halted<bool> {
        let v = match &e.kind {
            ExprKind::Unary(UnOp::Not, x) => return Ok(!self.judge(env, x, !told, seen)?),
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or | BinOp::Implies), l, r) => {
                // `a implies b` is `not a or b`.
                let mut denied = *op == BinOp::Implies;
                return self.logic(env, *op, l, r, |it, env, x| {
                    let told = told != std::mem::take(&mut denied);
                    it.judge(env, x, told, seen)
                });
            }
            ExprKind::Compare(first, rest) => self.compare(env, first, rest, |op, left, right, holds| {
                if holds == told {
                    let [left, right] = [left, right].map(|(at, v)| (at, v.clone()));
                    let was = Was::Compared { left, sign: sign(op), right };
                    seen.push(Seen { part: e.span, was });
                }
            })?,
            ExprKind::Is { value, pattern, .. } => {
                let v = self.eval(env, value)?;
                let holds = self.is(env, &v, pattern)?;
                if holds == Value::Bool(told) {
                    seen.push(Seen { part: e.span, was: Was::LookedAt((value.span, v)) });
                }
                holds
            }
            ExprKind::Method { recv, name, args } => {
                let (r, args) = self.receiver(env, recv, args)?;
                let v = self.method(r.clone(), name, args, e)?;
                // Where they come out the other way, they went through all items.
                let stopped = matches!((&**name, &v), ("all", Value::Bool(false)) | ("any", Value::Bool(true)));
                if stopped && let Some(item) = self.items(r, e.span)?.into_iter().nth(self.stopped) {
                    seen.push(Seen { part: e.span, was: Was::Item { item: (recv.span, item), holds: *name == "any" } });
                }
                v
            }
            _ => self.eval_kind(env, e)?,
        };
        match v {
            Value::Bool(holds) => Ok(holds),
            v => Err(self.not_bool(&v, e.span)),
        }
    }
}

fn sign(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Eq => "==",
        CmpOp::Ne => "!=",
        CmpOp::Lt => "<",
        CmpOp::Le => "<=",
        CmpOp::Gt => ">",
        CmpOp::Ge => ">=",
        CmpOp::In => "in",
    }
}
