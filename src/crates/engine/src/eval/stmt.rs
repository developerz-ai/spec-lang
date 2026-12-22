//! Statements and test steps.

use super::{Env, runtime};
use crate::display::{show, show_ty};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::{Failure, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use std::rc::Rc;
/// How a statement or block ended.
#[derive(Debug)]
pub enum Flow {
    Normal,
    Return(Value),
}

impl Interp<'_> {
    pub(crate) fn exec_block(&mut self, env: &mut Env, b: &Block) -> Halted<Flow> {
        let mark = env.mark();
        let r = self.exec_stmts(env, &b.stmts);
        env.truncate(mark);
        r
    }

    fn exec_stmts(&mut self, env: &mut Env, stmts: &[Stmt]) -> Halted<Flow> {
        for s in stmts {
            if let Flow::Return(v) = self.exec(env, s)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    /// Run one statement: tests run their bodies a statement at a time, so a
    /// failure names the step.
    pub fn exec(&mut self, env: &mut Env, s: &Stmt) -> Halted<Flow> {
        self.tick(s.span)?;
        let end = self.nest(Some(s.span), |it| it.exec_kind(env, s));
        self.did(env, s, &end);
        end
    }

    fn exec_kind(&mut self, env: &mut Env, s: &Stmt) -> Halted<Flow> {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => {
                let v = self.eval(env, value)?;
                if let Some(ty) = ty.as_ref().map(|t| env.ty(t))
                    && let Some(reason) = self.conform(&v, &ty)?
                {
                    return Err(Diag::error(
                        "E-CLAIM",
                        s.span,
                        format!("`{name}` is not a {}: {reason}", show_ty(self.prog, &ty)),
                    )
                    .into());
                }
                env.push(name, v);
            }
            StmtKind::Assign { place, value } => {
                let v = self.eval(env, value)?;
                let keys = self.keys(env, place)?;
                self.assign(env, place, &keys, v)?;
            }
            StmtKind::Mutate { place, op, args } => {
                let args = self.eval_all(env, args)?;
                let keys = self.keys(env, place)?;
                self.mutate(env, place, &keys, *op, args, s.span)?;
            }
            StmtKind::MemberCall { place, name, args } => self.member_call(env, place, name, args, s.span)?,
            StmtKind::Match { scrutinee, arms } => return self.match_stmt(env, scrutinee, arms),
            StmtKind::Expr(e) => {
                self.eval(env, e)?;
            }
            StmtKind::Return(v) => {
                let v = match v {
                    Some(e) => self.eval(env, e)?,
                    None => Value::Unit,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Assert(e) => {
                self.premise(e.span, true);
                match self.eval(env, e)? {
                    Value::Bool(true) => {}
                    Value::Bool(false) => return Err(self.assert_failed(env, e)),
                    v => return Err(self.not_bool(&v, e.span)),
                }
            }
            StmtKind::For { var, iter, body } => {
                let it = self.eval(env, iter)?;
                let items = self.items(it, iter.span)?;
                for x in items {
                    let mark = env.mark();
                    env.push(var, x);
                    let r = self.exec_block(env, body);
                    env.truncate(mark);
                    if let Flow::Return(v) = r? {
                        return Ok(Flow::Return(v));
                    }
                }
            }
            StmtKind::While { cond, body } => loop {
                let mark = env.mark();
                let again = self.eval(env, cond)?;
                self.went(cond.span, &again);
                self.decides("while", cond.span, &again);
                match again {
                    Value::Bool(true) => {}
                    Value::Bool(false) => break,
                    v => return Err(self.not_bool(&v, cond.span)),
                }
                let flow = self.exec_block(env, body)?;
                env.truncate(mark);
                if let Flow::Return(v) = flow {
                    return Ok(Flow::Return(v));
                }
            },
            StmtKind::If { cond, then, els } => {
                let mark = env.mark();
                let holds = self.eval(env, cond)?;
                self.went(cond.span, &holds);
                self.decides("if", cond.span, &holds);
                let flow = match holds {
                    Value::Bool(true) => self.exec_block(env, then)?,
                    Value::Bool(false) => match els {
                        Some(b) => self.exec_block(env, b)?,
                        None => Flow::Normal,
                    },
                    v => return Err(self.not_bool(&v, cond.span)),
                };
                env.truncate(mark);
                if let Flow::Return(v) = flow {
                    return Ok(Flow::Return(v));
                }
            }
            StmtKind::Expect { subject, expect } => {
                self.premise(subject.span, true);
                self.expect(env, subject, expect, s.span)?;
            }
        }
        Ok(Flow::Normal)
    }

    /// A `match` as a statement: the block of the first arm that matches, whose `return` is the declaration's.
    fn match_stmt(&mut self, env: &mut Env, scrutinee: &Expr, arms: &[StmtArm]) -> Halted<Flow> {
        let v = self.eval(env, scrutinee)?;
        for arm in arms {
            let mark = env.mark();
            if self.matches(env, &v, &arm.pattern)? {
                self.went(arm.span, &Value::Bool(true));
                self.takes(arm.span);
                let flow = self.exec_block(env, &arm.body);
                env.truncate(mark);
                return flow;
            }
            env.truncate(mark);
        }
        Err(runtime(scrutinee.span, format!("no arm matches {}", show(self.prog, &v))))
    }

    /// The elements a `for` visits, computed once before the loop.
    pub(crate) fn items(&self, v: Value, span: spec_lang_syntax::Span) -> Halted<Vec<Value>> {
        match v {
            Value::List(xs) => Ok((*xs).clone()),
            Value::Set(xs) => Ok(xs.iter().cloned().collect()),
            Value::Range(r) => {
                let (Value::Int(lo), Value::Int(hi)) = (&r.lo, &r.hi) else {
                    return Err(Halt::unsupported(span, "the elements of a range that is not of Int"));
                };
                let (lo, end) = (*lo, if r.inclusive { *hi } else { hi - 1 });
                if end.saturating_sub(lo) > 10_000_000 {
                    return Err(runtime(span, "a range of more than ten million numbers"));
                }
                Ok((lo..=end).map(Value::Int).collect())
            }
            other => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`for` needs a List, Set or range, found {}", show(self.prog, &other)),
            )
            .into()),
        }
    }

    fn assert_failed(&mut self, env: &mut Env, e: &Expr) -> Halt {
        let mut d = Diag::new(
            spec_lang_diag::Severity::Failure,
            "F-TEST",
            format!("assert {} is false", self.prog.snippet(e.span)),
        )
        .with_span(e.span);
        // Both sides are asked again to be shown: nobody who watches the run is told of that.
        let watch = self.watch.take();
        if let ExprKind::Compare(l, rest) = &e.kind
            && let [(CmpOp::Eq, r)] = rest.as_slice()
            && let (Ok(a), Ok(b)) = (self.eval(env, l), self.eval(env, r))
        {
            d = d.with_expected(show(self.prog, &b), show(self.prog, &a));
        }
        self.watch = watch;
        Halt::Check(Box::new(d))
    }

    /// A test step `subject -> value;` or `subject -> fail E;`.
    fn expect(&mut self, env: &mut Env, subject: &Expr, expect: &Expect, span: spec_lang_syntax::Span) -> Halted<()> {
        let prog = self.prog;
        let text = |r: &Result<Value, Rc<Failure>>| match r {
            Ok(v) => show(prog, v),
            Err(f) => show(prog, &Value::Failure(f.clone())),
        };
        let got = match self.eval(env, subject) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(h),
        };
        if let Some(record) = &mut self.record {
            record.line(&text(&got));
        }
        let wanted = match expect {
            Expect::Value(e) => Ok(self.eval(env, e)?),
            Expect::Fail(f) => Err(self.failure(env, f)?),
        };
        let ok = match (&got, &wanted) {
            (Ok(a), Ok(b)) => a == b,
            (Err(a), Err(b)) => a.name == b.name && (b.data.is_empty() || a.data == b.data),
            _ => false,
        };
        if ok {
            return Ok(());
        }
        let d = Diag::new(
            spec_lang_diag::Severity::Failure,
            "F-TEST",
            format!("{} gave {}", self.prog.snippet(subject.span), text(&got)),
        )
        .with_span(span)
        .with_expected(text(&wanted), text(&got));
        Err(Halt::Check(Box::new(d)))
    }
}
