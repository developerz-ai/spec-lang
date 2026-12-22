//! `conform`: whether a value is of a declared type, claims included. The
//! base is checked first, then the claim; collections item by item (a map's
//! keys, then its values); records and variants field by field.

use super::machine::{Env, Halt, Halted, Machine};
use super::show::show;
use super::value::{Value, new_type};
use crate::program::TypeDef;
use crate::ty::{ClaimId, DTy};
use spec_lang_ir::dim_text;

impl<'l> Machine<'l> {
    /// `Ok(None)`: it is; `Ok(Some(reason))`: it is not.
    pub fn conform(&mut self, v: &Value<'l>, ty: &DTy) -> Halted<'l, Option<String>> {
        self.nest(None, |m| m.conform_kind(v, ty))
    }

    fn conform_kind(&mut self, v: &Value<'l>, ty: &DTy) -> Halted<'l, Option<String>> {
        let lir = self.lir;
        let no = |what: &str| Ok(Some(format!("{} is not {what}", show(lir, v))));
        match (ty, v) {
            (DTy::Unit, Value::Unit)
            | (DTy::Bool, Value::Bool(_))
            | (DTy::Int, Value::Int(_))
            | (DTy::Time, Value::Time(_))
            | (DTy::Id(_), Value::Id(_))
            | (DTy::Text, Value::Text(_))
            | (DTy::Float, Value::Float(_))
            | (DTy::Date, Value::Date(_))
            | (DTy::Url, Value::Url(_))
            | (DTy::Token, Value::Token(_))
            | (DTy::Bytes, Value::Bytes(_)) => Ok(None),
            (DTy::Decimal { scale }, Value::Decimal(_, s)) if s == scale => Ok(None),
            (DTy::Exact, Value::Exact(_)) => Ok(None),
            (DTy::Word(w), Value::Word(v, _)) if v == w => Ok(None),
            (DTy::Qty(of, unit), Value::Qty(x, other)) if **other == *unit => self.conform(x, of),
            (DTy::Between { of, lo, hi, inclusive }, _) => {
                if let Some(other) = self.conform(v, of)? {
                    return Ok(Some(other));
                }
                let inside =
                    matches!(v.bare(), Value::Int(n) if n >= *lo && if *inclusive { n <= *hi } else { n < *hi });
                if inside { Ok(None) } else { no("in its range") }
            }
            (DTy::FloatRange { of, lo, hi, inclusive }, _) => {
                if let Some(other) = self.conform(v, of)? {
                    return Ok(Some(other));
                }
                let inside =
                    matches!(v.bare(), Value::Float(x) if x >= *lo && if *inclusive { x <= *hi } else { x < *hi });
                if inside { Ok(None) } else { no("in its range") }
            }
            (DTy::Unit, _) => no("()"),
            (DTy::Bool, _) => no("a Bool"),
            (DTy::Int, _) => no("an Int"),
            (DTy::Time, _) => no("a Time"),
            (DTy::Id(_), _) => no("an Id"),
            (DTy::Text, _) => no("Text"),
            (DTy::Float, _) => no("a Float"),
            (DTy::Date, _) => no("a Date"),
            (DTy::Url, _) => no("a Url"),
            (DTy::Token, _) => no("a Token"),
            (DTy::Bytes, _) => no("Bytes"),
            (DTy::Decimal { .. } | DTy::Exact, _) => no("a Decimal of its digits"),
            (DTy::Word(w), _) => no(&format!("a {}", w.name())),
            (DTy::Qty(_, unit), _) => no(&format!("a number of {}", dim_text(unit))),
            (DTy::Range { lo, hi, inclusive }, Value::Int(n)) => {
                let ok = *n >= *lo && if *inclusive { *n <= *hi } else { *n < *hi };
                if ok { Ok(None) } else { no(&format!("in {lo}{}{hi}", if *inclusive { "..=" } else { "..<" })) }
            }
            (DTy::Range { .. }, _) => no("an Int"),
            (DTy::Option(inner), Value::Variant(t, tag, fields)) if *t == lir.option_type => {
                if *tag == spec_lang_ir::SOME_TAG {
                    match fields.first() {
                        Some(x) => self.conform(x, inner),
                        None => Ok(Some("Some without a value".into())),
                    }
                } else {
                    Ok(None)
                }
            }
            (DTy::Option(_), _) => no("an Option"),
            (DTy::List(t), Value::List(xs)) => self.all(xs.iter(), t),
            (DTy::Set(t), Value::Set(xs)) => self.all(xs.iter(), t),
            (DTy::Map(k, t), Value::Map(m)) => {
                if let Some(r) = self.all(m.keys(), k)? {
                    return Ok(Some(r));
                }
                self.all(m.values(), t)
            }
            (DTy::List(_), _) => no("a List"),
            (DTy::Set(_), _) => no("a Set"),
            (DTy::Map(..), _) => no("a Map"),
            (DTy::Tuple(ts), Value::Tuple(xs)) if ts.len() == xs.len() => {
                for (t, x) in ts.iter().zip(xs.iter()) {
                    if let Some(r) = self.conform(x, t)? {
                        return Ok(Some(r));
                    }
                }
                Ok(None)
            }
            (DTy::Tuple(ts), _) => no(&format!("a tuple of {}", ts.len())),
            (DTy::Where(base, claim), _) => {
                if let Some(r) = self.conform(v, base)? {
                    return Ok(Some(r));
                }
                self.claim(v, *claim)
            }
            (DTy::Named(t), _) => {
                let decl = lir.ty(*t);
                match &decl.def {
                    TypeDef::Alias { of } => self.conform(v, of),
                    TypeDef::Record { fields } => match v {
                        Value::Record(u, vals) if u == t => {
                            for (f, x) in fields.iter().zip(vals.iter()) {
                                if let Some(r) = self.conform(x, &f.check)? {
                                    return Ok(Some(format!("field `{}`: {r}", f.name)));
                                }
                            }
                            Ok(None)
                        }
                        _ => no(&format!("a {}", self.lir.written(&decl.info))),
                    },
                    TypeDef::Sum { variants } => match v {
                        Value::Variant(u, tag, vals) if u == t => match variants.get(*tag as usize) {
                            // Option and Result carry their payload's type at the use site.
                            Some(_) if decl.builtin => Ok(None),
                            Some(var) => {
                                for (f, x) in var.fields.iter().zip(vals.iter()) {
                                    if let Some(r) = self.conform(x, &f.check)? {
                                        return Ok(Some(format!("field `{}`: {r}", f.name)));
                                    }
                                }
                                Ok(None)
                            }
                            None => no("a declared variant"),
                        },
                        _ => no(&format!("a {}", self.lir.written(&decl.info))),
                    },
                    TypeDef::Template => no("a type: it is a generic declaration"),
                    TypeDef::RuleSet { rules } => match v {
                        Value::Event(e) if rules.contains(&e.rule) => Ok(None),
                        _ => no("a call of one of its rules"),
                    },
                }
            }
            (DTy::Regex | DTy::Data | DTy::Len { .. }, _) => Err(new_type(ty)),
            (DTy::Func(..), Value::Func(_)) | (DTy::Trace(_), Value::Trace(_)) | (DTy::Unchecked(_), _) => Ok(None),
            (DTy::Func(..), _) => no("a function"),
            (DTy::Trace(_), _) => no("a Trace"),
        }
    }

    /// Whether a claim holds of a value: `Ok(None)` when it does.
    pub(crate) fn claim(&mut self, v: &Value<'l>, claim: ClaimId) -> Halted<'l, Option<String>> {
        let lir = self.lir;
        let c = lir.claim(claim);
        let mut env = Env::default();
        env.push("self", v.clone());
        match self.eval(&mut env, &c.body) {
            Ok(Value::Bool(true)) => Ok(None),
            Ok(Value::Bool(false)) => Ok(Some(format!("`{}` is false for {}", c.text, show(lir, v)))),
            Ok(other) => Ok(Some(format!("the claim gave {} instead of a Bool", show(lir, &other)))),
            Err(Halt::Fail(f)) => Ok(Some(format!("the claim failed with {}", f.name))),
            Err(h) => Err(h),
        }
    }

    fn all<'a>(&mut self, xs: impl Iterator<Item = &'a Value<'l>>, t: &DTy) -> Halted<'l, Option<String>>
    where
        'l: 'a,
    {
        for x in xs {
            if let Some(r) = self.conform(x, t)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
}
