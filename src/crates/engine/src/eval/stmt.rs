//! Statements and test steps.

use super::{Env, runtime};
use crate::display::{exact, show, show_as, show_ty};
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
                let v = self.eval_often(env, value)?;
                if let Some(ty) = ty.as_ref().map(|t| env.ty(t))
                    && let Some(reason) = self.conform(&v, &ty, self.labels.at(s.span))?
                {
                    return Err(Diag::error(
                        "E-CLAIM",
                        s.span,
                        format!("`{name}` is not a {}: {reason}", show_ty(self.prog, &ty)),
                    )
                    .into());
                }
                env.push(*name, v);
            }
            StmtKind::Assign { place, value } => {
                let v = self.eval_often(env, value)?;
                let keys = self.keys(env, place)?;
                self.ask_write(place, &keys, None)?;
                self.may_write(place, &keys, Some(&v), None)?;
                let touched = self.touched(place, &keys);
                self.assign(env, place, &keys, v)?;
                touched.map_or(Ok(()), |t| self.moved(env, &keys, &t))?;
            }
            StmtKind::Mutate { place, op, args } => {
                let args = self.eval_all(env, args)?;
                let keys = self.keys(env, place)?;
                let last = if entries::is_keyed(self.prog, place, *op) { args.first() } else { None };
                self.ask_write(place, &keys, last)?;
                self.may_write(place, &keys, None, last)?;
                let touched = self.touched(place, &keys);
                self.mutate(env, place, &keys, *op, args, s.span)?;
                touched.map_or(Ok(()), |t| self.moved(env, &keys, &t))?;
            }
            // `spec_lang_types::settle` has made each the call it is.
            StmtKind::MemberCall { .. } => return Err(Halt::unsupported(s.span, s.kind.form())),
            StmtKind::Match { scrutinee, arms } => return self.match_stmt(env, scrutinee, arms),
            StmtKind::Expr(e) => {
                self.eval_often(env, e)?;
            }
            StmtKind::Return(v) => {
                let v = match v {
                    Some(e) => self.eval_often(env, e)?,
                    None => Value::Unit,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Assert(e) => {
                self.premise(e.span, true);
                let mut seen = Vec::new();
                if !self.judge(env, e, false, &mut seen)? {
                    let d = Diag::assert_failed(e.span, seen, |at| self.prog.snippet(at), |(at, v)| self.told(*at, v));
                    return Err(Halt::Check(Box::new(d)));
                }
            }
            StmtKind::For { var, iter, body } => {
                let it = self.eval_often(env, iter)?;
                let items = self.items(it, iter.span)?;
                for x in items {
                    let mark = env.mark();
                    env.push(*var, x);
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
                let holds = self.eval_often(env, cond)?;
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
        Err(runtime(scrutinee.span, format!("no arm matches {}", self.told(scrutinee.span, &v))))
    }

    /// The elements a `for` visits, computed once before the loop.
    pub(crate) fn items(&self, v: Value, span: spec_lang_syntax::Span) -> Halted<Vec<Value>> {
        match v {
            Value::List(xs) | Value::Array(xs) => Ok(Rc::unwrap_or_clone(xs)),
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

    /// A test step `subject -> value;` or `subject -> fail E;`.
    fn expect(&mut self, env: &mut Env, subject: &Expr, expect: &Expect, span: spec_lang_syntax::Span) -> Halted<()> {
        let prog = self.prog;
        let whole = |r: &Result<Value, Rc<Failure>>| match r {
            Ok(v) => exact(prog, v),
            Err(f) => exact(prog, &Value::Failure(f.clone())),
        };
        let got = match self.eval(env, subject) {
            Ok(v) => Ok(v),
            Err(Halt::Fail(f)) => Err(f),
            Err(h) => return Err(h),
        };
        if let Some(record) = &mut self.record {
            record.line(&whole(&got));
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
        let wants = if let Expect::Value(e) = expect { self.labels.at(e.span) } else { LabelSet::NONE };
        let gives = self.labels.at(subject.span);
        let text = |labels: LabelSet, r: &Result<Value, Rc<Failure>>| match r {
            Ok(v) => show_as(prog, labels, v),
            Err(f) => show(prog, &Value::Failure(f.clone())),
        };
        let d = Diag::new(
            spec_lang_diag::Severity::Failure,
            "F-TEST",
            format!("{} gave {}", self.prog.snippet(subject.span), text(gives, &got)),
        )
        .with_span(span)
        .with_sides(text(wants, &wanted), text(gives, &got));
        let d = if let Err(f) = &got { self.why_refused(d, f) } else { d };
        Err(Halt::Check(Box::new(d)))
    }
}
