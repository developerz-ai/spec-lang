//! Whether a value is of a type, claims included. Claims are checked where a
//! value enters a type from outside: arguments, results, fields at
//! construction, state writes and `@given` values.

use crate::display::{show, show_ty};
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::num::Ratio;
use spec_lang_ir::*;

/// The type a range has when `v`, an `Int` or a `Time`, may be in it.
fn base_of(v: &Value) -> Ty {
    if let Value::Time(_) = v { Ty::Time } else { Ty::Int }
}

impl Interp<'_> {
    /// `Ok(None)` when `v` is a `ty`; `Ok(Some(reason))` when it is not.
    pub fn conform(&mut self, v: &Value, ty: &Ty) -> Halted<Option<String>> {
        self.nest(None, |it| it.conform_kind(v, ty))
    }

    fn conform_kind(&mut self, v: &Value, ty: &Ty) -> Halted<Option<String>> {
        let no = |what: &str| Ok(Some(format!("{} is not {what}", show(self.prog, v))));
        match (ty, v) {
            (Ty::Unit, Value::Unit)
            | (Ty::Bool, Value::Bool(_))
            | (Ty::Int, Value::Int(_))
            | (Ty::Text, Value::Text(_))
            | (Ty::Bytes, Value::Bytes(_))
            | (Ty::Time, Value::Time(_))
            | (Ty::Regex, Value::Regex(_))
            | (Ty::Url, Value::Url(_))
            | (Ty::Date, Value::Date(_))
            | (Ty::Token, Value::Token(_))
            | (Ty::Float, Value::Float(_))
            | (Ty::Id(_), Value::Id(_)) => Ok(None),
            (Ty::Unit, _) => no("()"),
            (Ty::Bool, _) => no("a Bool"),
            (Ty::Int, _) => no("an Int"),
            (Ty::Text, _) => no("Text"),
            (Ty::Time, _) => no("a Time"),
            (Ty::Range(r), Value::Int(n) | Value::Time(n)) if r.base == base_of(v) => {
                let n = Ratio::from(*n);
                let ok = n >= r.lo && if r.inclusive { n <= r.hi } else { n < r.hi };
                if ok { Ok(None) } else { no(&format!("in {}", show_ty(self.prog, ty))) }
            }
            (Ty::Range(r), _) if r.base == Ty::Int => no("an Int"),
            (Ty::Range(r), _) if r.base == Ty::Time => no("a Time"),
            (Ty::Option(inner), Value::Variant(t, tag, fields)) if *t == self.prog.option_type => {
                if *tag == SOME_TAG {
                    match fields.first() {
                        Some(x) => self.conform(x, inner),
                        None => Ok(Some("Some without a value".into())),
                    }
                } else {
                    Ok(None)
                }
            }
            (Ty::Option(_), _) => no("an Option"),
            (Ty::List(t), Value::List(xs)) => self.all_conform(xs.iter(), t),
            (Ty::Set(t), Value::Set(xs)) => self.all_conform(xs.iter(), t),
            (Ty::Map(k, t), Value::Map(m)) => {
                if let Some(r) = self.all_conform(m.keys(), k)? {
                    return Ok(Some(r));
                }
                self.all_conform(m.values(), t)
            }
            (Ty::List(_), _) => no("a List"),
            (Ty::Set(_), _) => no("a Set"),
            (Ty::Map(..), _) => no("a Map"),
            (Ty::Tuple(ts), Value::Tuple(xs)) if ts.len() == xs.len() => {
                for (t, x) in ts.iter().zip(xs.iter()) {
                    if let Some(r) = self.conform(x, t)? {
                        return Ok(Some(r));
                    }
                }
                Ok(None)
            }
            (Ty::Tuple(ts), _) => no(&format!("a tuple of {}", ts.len())),
            (Ty::Where(base, claim), _) => {
                if let Some(r) = self.conform(v, base)? {
                    return Ok(Some(r));
                }
                self.claim(v, claim)
            }
            (Ty::Named(t, args), _) => match &self.prog.ty(*t).def {
                TypeDef::Alias(a) => self.conform(v, &a.subst(args)),
                TypeDef::Record(fields) => match v {
                    Value::Record(u, vals) if u == t => self.fields_conform(fields, args, vals),
                    _ => no(&format!("a {}", self.prog.ty(*t).info.name)),
                },
                TypeDef::Sum(variants) => match v {
                    Value::Variant(u, tag, vals) if u == t => match variants.get(*tag as usize) {
                        // Option and Result carry the type of their payload in the use site, not here.
                        Some(var) if *t != self.prog.option_type && *t != self.prog.result_type => {
                            self.fields_conform(&var.fields, args, vals)
                        }
                        Some(_) => Ok(None),
                        None => no("a declared variant"),
                    },
                    _ => no(&format!("a {}", self.prog.ty(*t).info.name)),
                },
                TypeDef::Rules(set) => match v {
                    Value::Event(e) if e.rule().is_some_and(|r| set.rules.contains(&r)) => Ok(None),
                    _ => no("a call of one of its rules"),
                },
            },
            (Ty::Trace(_), Value::Trace(_)) => Ok(None),
            (Ty::Trace(_), _) => no("a Trace"),
            (Ty::Func(..), Value::Func(_)) | (Ty::RangeOf(_), Value::Range(..)) => Ok(None),
            (Ty::Func(..), _) => no("a function"),
            (Ty::RangeOf(_), _) => no("a range"),
            (Ty::Atomic(inner) | Ty::Replicated(inner, _), _) => self.conform(v, inner),
            (
                Ty::Bytes
                | Ty::Regex
                | Ty::Url
                | Ty::Date
                | Ty::Token
                | Ty::Data
                | Ty::Float
                | Ty::Word(_)
                | Ty::Decimal(_)
                | Ty::Qty(..)
                | Ty::Id(_)
                | Ty::Range(_)
                | Ty::Len(..)
                | Ty::Array(..),
                _,
            ) => self.conform_value(v, ty),
            (Ty::Param(_), _) => Err(self.untyped(ty)),
        }
    }

    /// A number with a unit or a width, a sized text, an array: what is checked by the value and not by its shape.
    fn conform_value(&mut self, _v: &Value, ty: &Ty) -> Halted<Option<String>> {
        Err(self.untyped(ty))
    }

    /// The engine has no values of `ty`.
    fn untyped(&self, ty: &Ty) -> Halt {
        Halt::unplaced(format!("the type `{}`", show_ty(self.prog, ty)))
    }

    /// Whether a claim holds of `v`: `Ok(None)` when it does.
    pub(crate) fn claim(&mut self, v: &Value, of: &ClaimUse) -> Halted<Option<String>> {
        let claim = self.prog.claim(of.id);
        let mut env = Env::of(&of.args);
        env.push("self", v.clone());
        match self.eval(&mut env, &claim.expr) {
            Ok(Value::Bool(true)) => Ok(None),
            Ok(Value::Bool(false)) => {
                Ok(Some(format!("`{}` is false for {}", self.prog.snippet(claim.expr.span), show(self.prog, v))))
            }
            Ok(other) => Ok(Some(format!("the claim gave {} instead of a Bool", show(self.prog, &other)))),
            Err(Halt::Fail(f)) => Ok(Some(format!("the claim failed with {}", f.name))),
            Err(h) => Err(h),
        }
    }

    /// Every field of a record or variant, claims included.
    fn fields_conform(&mut self, fields: &[Field], args: &[TyArg], vals: &[Value]) -> Halted<Option<String>> {
        for (f, x) in fields.iter().zip(vals) {
            if let Some(r) = self.conform(x, &f.ty.subst(args))? {
                return Ok(Some(format!("field `{}`: {r}", f.name)));
            }
        }
        Ok(None)
    }

    fn all_conform<'a>(&mut self, xs: impl Iterator<Item = &'a Value>, t: &Ty) -> Halted<Option<String>> {
        for x in xs {
            if let Some(r) = self.conform(x, t)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
}
