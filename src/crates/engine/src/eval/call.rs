//! Calls with a known callee, record construction and `.with`.

use super::{Env, Key, runtime};
use crate::display::{show, show_as, show_ty};
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::{Diag, Limit};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Type;
use spec_lang_world::stack;
use std::rc::Rc;

/// A place that a call changes, `mut seats[no]`, and its keys as they were when the call began.
struct Lent<'a> {
    param: usize,
    place: &'a Place,
    keys: Vec<Key>,
}

/// Whether each parameter has its argument, written in the order of the parameters, and none is lent to be changed.
fn is_as_declared(args: &Args) -> bool {
    let is_plain =
        |x: &Option<Expr>| x.as_ref().is_some_and(|x| !matches!(x.kind, ExprKind::Borrow { mutable: true, .. }));
    args.iter().all(is_plain) && args.written().is_sorted()
}

impl<'p> Interp<'p> {
    pub(crate) fn eval_call(
        &mut self,
        env: &mut Env,
        e: &Expr,
        callee: Callee,
        targs: &[TyArg],
        args: &Args,
    ) -> Halted<Value> {
        let span = e.span;
        let targs = match callee {
            _ if !targs.is_empty() => env.args(targs),
            Callee::Record(_) | Callee::Variant(..) => self.parts_of(env, e),
            _ => env.found(self.typed.inst(e)),
        };
        if let Callee::Fn(f) = callee
            && is_as_declared(args)
        {
            let params = &self.prog.func(f).params;
            let mut own = Env::for_call(targs, self.rooms.pop().unwrap_or_default());
            for (p, x) in params.iter().zip(args.iter().flatten()) {
                let v = self.eval(env, x)?;
                own.push(p.name, v);
            }
            return self.call_bound(f, own).map_err(|halt| self.at_argument(halt, callee, args, span));
        }
        if let Some(fields) = self.fields_made(callee)
            && is_as_declared(args)
        {
            let parts = self.parts(env, args.iter().flatten())?;
            for (f, v) in fields.iter().zip(&*parts) {
                self.check_field(f, &targs, v, span)?;
            }
            match callee {
                Callee::Record(t) => return self.whole_record(t, parts, span),
                Callee::Variant(t, tag) => return Ok(Value::Variant(t, tag, parts)),
                _ => {}
            }
        }
        let (vals, lent) = self.args_and_lent(env, args)?;
        let gave = self.call(callee, &targs, vals, span).map_err(|halt| self.at_argument(halt, callee, args, span))?;
        if !lent.is_empty() {
            let left = self.take_left();
            for (Lent { place, keys, .. }, v) in lent.iter().zip(left) {
                self.ask_write(place, keys, None)?;
                self.may_write(place, keys, Some(&v), None)?;
                // A move of a `flow` that the callee made is one of the rule that lent the place.
                let touched = self.touched(place, keys);
                self.assign(env, place, keys, v)?;
                touched.map_or(Ok(()), |t| self.moved(env, keys, &t))?;
            }
        }
        Ok(gave)
    }

    /// The fields that a constructor takes. What an `Option` holds is asked where that is used.
    fn fields_made(&self, callee: Callee) -> Option<&'p [Field]> {
        match callee {
            Callee::Record(t) => match &self.prog.ty(t).def {
                TypeDef::Record(fields) => Some(fields),
                _ => None,
            },
            Callee::Variant(t, _) if t == self.prog.option_type => Some(&[]),
            Callee::Variant(t, tag) => match &self.prog.ty(t).def {
                TypeDef::Sum(variants) => variants.get(tag as usize).map(|v| v.fields.as_slice()),
                _ => None,
            },
            _ => None,
        }
    }

    /// An argument that is not of its type is the fault of who wrote it: `halt`, said of a parameter of `callee`, points
    /// at the argument, and at the call where the parameter took its default.
    fn at_argument(&mut self, halt: Halt, callee: Callee, args: &Args, call: Span) -> Halt {
        let (params, info) = match callee {
            Callee::Fn(f) => (&self.prog.func(f).params, &self.prog.func(f).info),
            Callee::Rule(r) => (&self.prog.rule(r).params, &self.prog.rule(r).info),
            _ => return halt,
        };
        match halt {
            Halt::Fatal(mut d) if d.code == "E-CLAIM" => {
                if let Some(i) = params.iter().position(|p| Some(p.span) == d.span) {
                    d.span = Some(args.get(i).and_then(Option::as_ref).map_or(call, |x| x.span));
                    d.decl = None;
                    d.notes.push(format!("it is a parameter of `{}`", self.prog.qualified(info)));
                }
                self.out_of_a_library(d, call)
            }
            Halt::Fatal(d) => {
                let d = self.round(d, callee, call);
                self.out_of_a_library(d, call)
            }
            other => other,
        }
    }

    /// What got too deep is told with the calls that it goes round in, at the first of them: `` `m.ping` calls `m.pong` calls
    /// `m.ping` ``. Each call that it comes out of adds itself, until one is met again.
    fn round(&mut self, mut d: Box<Diag>, callee: Callee, call: Span) -> Box<Diag> {
        let to = match callee {
            Callee::Fn(f) => DeclRef::Fn(f),
            Callee::Rule(r) => DeclRef::Rule(r),
            _ => return d,
        };
        let Some(deep) = self.deep.as_mut().filter(|_| d.limit == Some(Limit::Depth)) else { return d };
        let before = deep.iter().position(|(of, _)| *of == to);
        deep.push((to, call));
        let Some(before) = before else { return d };
        // Who calls, and where, from the outside in. The ring begins with whoever is declared first, however it was entered.
        let calls = deep.split_off(before);
        self.deep = None;
        let mut ring: Vec<(DeclRef, Span)> = calls.windows(2).rev().map(|two| (two[1].0, two[0].1)).collect();
        let first = (0..ring.len()).min_by_key(|&i| {
            let at = self.prog.info(ring[i].0).span;
            (at.file, at.lo)
        });
        ring.rotate_left(first.unwrap_or(0));
        let names =
            ring.iter().chain(ring.first()).map(|(of, _)| format!("`{}`", self.prog.qualified(self.prog.info(*of))));
        d.message = format!("{}: {}", names.collect::<Vec<_>>().join(" calls "), stack::nested());
        d.notes.push("end the recursion by a condition, or bound the number that it begins with".into());
        d.span = ring.first().map(|(_, at)| *at);
        d.decl = None;
        d
    }

    /// What a library stops at is told at the call that the program makes: nobody can change a line of the library. Where
    /// it stopped there is a note.
    fn out_of_a_library(&self, mut d: Box<Diag>, call: Span) -> Halt {
        if let Some(at) =
            d.span.filter(|at| self.prog.is_of_a_library(at.file) && !self.prog.is_of_a_library(call.file))
        {
            d.notes.push(format!("it stops at `{}` ({})", self.prog.snippet(at), self.prog.location(at)));
            d.span = Some(call);
            d.decl = None;
        }
        Halt::Fatal(d)
    }

    fn call(&mut self, callee: Callee, targs: &[TyArg], vals: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        match callee {
            Callee::Fn(f) => self.call_fn(f, targs, vals),
            Callee::Rule(r) => {
                self.ask_call(r, &vals, span)?;
                self.rule_called(r, targs, vals)
            }
            Callee::Record(t) => {
                let TypeDef::Record(fields) = &self.prog.ty(t).def else {
                    return Err(runtime(span, "not a record type"));
                };
                let vals = self.fields_of(fields, targs, vals, span)?;
                self.whole_record(t, Rc::from(vals), span)
            }
            Callee::Variant(t, tag) => {
                let TypeDef::Sum(vs) = &self.prog.ty(t).def else {
                    return Err(runtime(span, "not a sum type"));
                };
                let Some(v) = vs.get(tag as usize) else {
                    return Err(runtime(span, "no such variant"));
                };
                let vals = if t == self.prog.option_type {
                    vals.into_iter().flatten().collect()
                } else {
                    self.fields_of(&v.fields, targs, vals, span)?
                };
                Ok(Value::Variant(t, tag, Rc::from(vals)))
            }
            Callee::Effect(e) => self.run_effect(e, vals, span),
            Callee::Id => self.id_of(vals, span),
            Callee::Token => self.token_of(vals, span),
            Callee::Word(w) => self.word(w, vals, span),
            Callee::OnType(w, op) => self.on_type(w, op, vals, span),
        }
    }

    /// The arguments by parameter, `None` for one that takes its default. They run in the order they are written.
    pub(crate) fn eval_args(&mut self, env: &mut Env, args: &Args) -> Halted<Vec<Option<Value>>> {
        self.args_and_lent(env, args).map(|(vals, _)| vals)
    }

    /// [`Self::eval_args`], and the places among them that the call changes, in the order of its parameters.
    fn args_and_lent<'a>(&mut self, env: &mut Env, args: &'a Args) -> Halted<(Vec<Option<Value>>, Vec<Lent<'a>>)> {
        let (mut out, mut lent) = (vec![None; args.len()], Vec::new());
        for i in args.written().iter().map(|i| *i as usize) {
            let (Some(slot), Some(Some(x))) = (out.get_mut(i), args.get(i)) else { continue };
            *slot = Some(match &x.kind {
                ExprKind::Borrow { mutable: true, place } => {
                    let keys = self.keys(env, place)?;
                    let v = self.root(env, place).and_then(|root| self.read(root, &keys, place.span))?;
                    lent.push(Lent { param: i, place, keys });
                    v
                }
                _ => self.eval(env, x)?,
            });
        }
        lent.sort_by_key(|l| l.param);
        Ok((out, lent))
    }

    /// The type arguments of the declared type that `e` gives.
    fn parts_of(&self, env: &Env, e: &Expr) -> Vec<TyArg> {
        match self.typed.ty(e) {
            Some(Type::Named(_, args)) => env.found(args),
            _ => Vec::new(),
        }
    }

    /// `try_call(f(x))`: `Ok` of the result, or `Err` of the failure.
    pub(super) fn try_call(&mut self, env: &mut Env, call: &Expr) -> Halted<Value> {
        let result = self.eval(env, call);
        if let Err(Halt::Fail(_)) = &result {
            self.missed = None;
        }
        match self.reply(&result) {
            Some(reply) => Ok(reply),
            None => result,
        }
    }

    /// Field values with defaults filled in and every claim checked.
    pub(super) fn fields_of(
        &mut self,
        fields: &[Field],
        targs: &[TyArg],
        vals: Vec<Option<Value>>,
        span: Span,
    ) -> Halted<Vec<Value>> {
        let mut out = Vec::with_capacity(fields.len());
        for (f, v) in fields.iter().zip(vals) {
            let v = match v {
                Some(v) => v,
                None => match &f.default {
                    Some(d) => self.eval(&mut Env::of(targs), d)?,
                    None => return Err(runtime(span, format!("missing field `{}`", f.name))),
                },
            };
            self.check_field(f, targs, &v, span)?;
            out.push(v);
        }
        Ok(out)
    }

    fn check_field(&mut self, f: &Field, targs: &[TyArg], v: &Value, span: spec_lang_syntax::Span) -> Halted<()> {
        let ty = f.ty.subst(targs);
        if self.is_plainly(v, &ty) {
            return Ok(());
        }
        if let Some(reason) = self.conform(v, &ty, LabelSet::of(&f.labels))? {
            return Err(Diag::error(
                "E-CLAIM",
                span,
                format!("field `{}` is not a {}: {reason}", f.name, show_ty(self.prog, &ty)),
            )
            .with_expected(show_ty(self.prog, &ty), show_as(self.prog, self.prog.labels_of(&f.labels, &f.ty), v))
            .into());
        }
        Ok(())
    }

    /// `r.with(f: v)`: a copy of a record with fields changed, claims checked.
    pub(crate) fn with(&mut self, env: &Env, e: &Expr, r: Value, changes: Vec<(Name, Value)>) -> Halted<Value> {
        let (span, targs) = (e.span, self.parts_of(env, e));
        let Value::Record(t, mut vals) = r else {
            return Err(runtime(span, format!("`.with` needs a record, found {}", show(self.prog, &r))));
        };
        let TypeDef::Record(fields) = &self.prog.ty(t).def else {
            return Err(runtime(span, "not a record type"));
        };
        for (name, v) in changes {
            let Some(i) = fields.iter().position(|f| f.name == name) else {
                return Err(Diag::error(
                    "E-TYPE-ARITY",
                    span,
                    format!("{} has no field `{name}`", self.prog.ty(t).info.name),
                )
                .into());
            };
            self.check_field(&fields[i], &targs, &v, span)?;
            Rc::make_mut(&mut vals)[i] = v;
        }
        self.whole_record(t, vals, span)
    }

    /// The record of these fields. Those of a layout come to its size.
    fn whole_record(&mut self, t: TypeId, vals: Rc<[Value]>, span: Span) -> Halted<Value> {
        let v = Value::Record(t, vals);
        match self.filled(t, &v)? {
            Some(reason) => Err(Diag::error("E-CLAIM", span, reason).into()),
            None => Ok(v),
        }
    }
}
