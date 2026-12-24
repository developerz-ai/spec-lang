//! `conform`: whether a value is of a declared type, claims included. The
//! base is checked first, then the claim; collections item by item (a map's
//! keys, then its values); records and variants field by field. What was found of a record or a variant is remembered.

use super::machine::{Env, Halt, Halted, Machine};
use super::show::{said, show};
use super::value::{Value, new_type};
use crate::program::{Field, TypeDef, set_of};
use crate::ty::{ClaimId, DTy};
use spec_lang_ir::{Date, LabelSet, TypeId, dim_text};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

type Fields<'l> = Vec<Value<'l>>;

/// The records and variants whose fields were found to be of their types, so that of a value which grows by one record
/// a step only the new one is asked. An entry speaks of the very fields that were looked at: while it is there no
/// others can lie in their place, and whoever changes them changes a copy or moves them away (`Rc::make_mut`).
#[derive(Debug, Default)]
pub(super) struct Found<'l> {
    /// By where the fields lie, the type and the variant.
    of: HashMap<(*const Fields<'l>, TypeId, u32), Weak<Fields<'l>>>,
    /// How many there may be before those of values that are gone are thrown out.
    room: usize,
}

impl<'l> Found<'l> {
    fn has(&self, t: TypeId, tag: u32, fields: &Rc<Fields<'l>>) -> bool {
        self.of.get(&(Rc::as_ptr(fields), t, tag)).is_some_and(|there| there.strong_count() > 0)
    }

    fn keep(&mut self, t: TypeId, tag: u32, fields: &Rc<Fields<'l>>) {
        if self.of.len() >= self.room {
            self.of.retain(|_, there| there.strong_count() > 0);
            self.room = 2 * self.of.len() + 64;
        }
        self.of.insert((Rc::as_ptr(fields), t, tag), Rc::downgrade(fields));
    }
}

/// Whether there is more to look at than the fields themselves; else it is asked again sooner than looked up.
fn is_deep(fields: &[Value<'_>]) -> bool {
    fields.iter().any(|x| match x {
        Value::Record(..) | Value::List(_) | Value::Set(_) | Value::Map(_) | Value::Tuple(_) => true,
        Value::Variant(_, _, held) => !held.is_empty(),
        _ => false,
    })
}

impl<'l> Machine<'l> {
    /// `Ok(None)`: it is; `Ok(Some(reason))`: it is not. `v` is in a place with these labels, so a reason does not say it.
    pub fn conform(&mut self, v: &Value<'l>, ty: &DTy, labels: LabelSet) -> Halted<'l, Option<String>> {
        self.nest(None, |m| m.conform_kind(v, ty, labels))
    }

    fn conform_kind(&mut self, v: &Value<'l>, ty: &DTy, labels: LabelSet) -> Halted<'l, Option<String>> {
        let lir = self.lir;
        let no = |what: &str| Ok(Some(format!("{} is not {what}", said(lir, labels, v))));
        match (ty, v) {
            (DTy::Unit, Value::Unit)
            | (DTy::Bool, Value::Bool(_))
            | (DTy::Int, Value::Int(_))
            | (DTy::Time, Value::Time(_))
            | (DTy::Id(_), Value::Id(_))
            | (DTy::Text, Value::Text(_))
            | (DTy::Float, Value::Float(_))
            | (DTy::Url, Value::Url(_))
            | (DTy::Token, Value::Token(_))
            | (DTy::Regex, Value::Regex(_))
            | (DTy::Bytes, Value::Bytes(_)) => Ok(None),
            (DTy::Date, Value::Date(days)) if Date::from_days(*days).is_some() => Ok(None),
            (DTy::Decimal { scale }, Value::Decimal(_, s)) if s == scale => Ok(None),
            (DTy::Exact, Value::Exact(_)) => Ok(None),
            (DTy::Word(w), Value::Word(v, _)) if v == w => Ok(None),
            (DTy::Qty(of, unit), Value::Qty(x, other)) if **other == *unit => self.conform(x, of, labels),
            (DTy::Between { of, lo, hi, inclusive }, _) => {
                if let Some(other) = self.conform(v, of, labels)? {
                    return Ok(Some(other));
                }
                let inside =
                    matches!(v.bare(), Value::Int(n) if n >= *lo && if *inclusive { n <= *hi } else { n < *hi });
                if inside { Ok(None) } else { no("in its range") }
            }
            (DTy::FloatRange { of, lo, hi, inclusive }, _) => {
                if let Some(other) = self.conform(v, of, labels)? {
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
            (DTy::Regex, _) => no("a Regex"),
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
                        Some(x) => self.conform(x, inner, labels),
                        None => Ok(Some("Some without a value".into())),
                    }
                } else {
                    Ok(None)
                }
            }
            (DTy::Option(_), _) => no("an Option"),
            (DTy::List(t), Value::List(xs)) => self.all(xs.iter(), t, labels),
            (DTy::Array(t, n), Value::List(xs)) if xs.len() as u64 == *n => self.all(xs.iter(), t, labels),
            (DTy::Atomic(t), v) => self.conform(v, t, labels),
            (DTy::Set(t), Value::Set(xs)) => self.all(xs.iter(), t, labels),
            (DTy::Map(k, t), Value::Map(m)) => {
                if let Some(r) = self.all(m.keys(), k, labels)? {
                    return Ok(Some(r));
                }
                self.all(m.values(), t, labels)
            }
            (DTy::List(_), _) => no("a List"),
            (DTy::Array(_, n), _) => no(&format!("an array of {n}")),
            (DTy::Set(_), _) => no("a Set"),
            (DTy::Map(..), _) => no("a Map"),
            (DTy::Tuple(ts), Value::Tuple(xs)) if ts.len() == xs.len() => {
                for (t, x) in ts.iter().zip(xs.iter()) {
                    if let Some(r) = self.conform(x, t, labels)? {
                        return Ok(Some(r));
                    }
                }
                Ok(None)
            }
            (DTy::Tuple(ts), _) => no(&format!("a tuple of {}", ts.len())),
            (DTy::Where(base, claim), _) => {
                if let Some(r) = self.conform(v, base, labels)? {
                    return Ok(Some(r));
                }
                self.claim(v, *claim, labels)
            }
            (DTy::Named(t), _) => {
                let decl = lir.ty(*t);
                match &decl.def {
                    TypeDef::Alias { of } => self.conform(v, of, labels.join(set_of(&decl.info.labels))),
                    TypeDef::Record { fields } => match v {
                        Value::Record(u, vals) if *u == lir.values_of(*t) => self.fields(*t, 0, fields, vals, labels),
                        _ => no(&format!("a {}", self.lir.written(&decl.info))),
                    },
                    TypeDef::Sum { variants } => match v {
                        Value::Variant(u, tag, vals) if *u == lir.values_of(*t) => match variants.get(*tag as usize) {
                            // Option and Result carry their payload's type at the use site.
                            Some(_) if decl.builtin => Ok(None),
                            Some(var) => self.fields(*t, *tag, &var.fields, vals, labels),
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
            (DTy::Len { of, lo, hi }, _) => {
                let size = match (&**of, v) {
                    (DTy::Text, Value::Text(t)) => t.chars().count() as u64,
                    (DTy::Bytes, Value::Bytes(b)) => b.len() as u64,
                    (DTy::Text | DTy::Bytes, _) => return self.conform(v, of, labels),
                    _ => return Err(new_type(ty)),
                };
                if (*lo..=*hi).contains(&size) {
                    Ok(None)
                } else {
                    no(&format!("of a size in {lo}..={hi}: it has {size}"))
                }
            }
            (DTy::Data, _) => Err(new_type(ty)),
            (DTy::Func(..), Value::Func(_)) | (DTy::Trace(_), Value::Trace(_)) | (DTy::Unchecked(_), _) => Ok(None),
            (DTy::Func(..), _) => no("a function"),
            (DTy::Trace(_), _) => no("a Trace"),
        }
    }

    /// What a record or a variant of type `t` holds, each value of the type of its field.
    fn fields(
        &mut self,
        t: TypeId,
        tag: u32,
        fields: &[Field],
        vals: &Rc<Fields<'l>>,
        labels: LabelSet,
    ) -> Halted<'l, Option<String>> {
        let deep = is_deep(vals);
        if deep && self.found.has(t, tag, vals) {
            return Ok(None);
        }
        for (f, x) in fields.iter().zip(vals.iter()) {
            if let Some(r) = self.conform(x, &f.check, labels.join(set_of(&f.labels)))? {
                return Ok(Some(format!("field `{}`: {r}", f.name)));
            }
        }
        if deep {
            self.found.keep(t, tag, vals);
        }
        Ok(None)
    }

    /// Whether a claim holds of a value: `Ok(None)` when it does.
    pub fn claim(&mut self, v: &Value<'l>, claim: ClaimId, labels: LabelSet) -> Halted<'l, Option<String>> {
        let lir = self.lir;
        let c = lir.claim(claim);
        let mut env = Env::default();
        env.push("self", v.clone());
        match self.eval(&mut env, &c.body) {
            Ok(Value::Bool(true)) => Ok(None),
            Ok(Value::Bool(false)) => Ok(Some(format!("`{}` is false for {}", c.text, said(lir, labels, v)))),
            Ok(other) => Ok(Some(format!("the claim gave {} instead of a Bool", show(lir, &other)))),
            Err(Halt::Fail(f)) => Ok(Some(format!("the claim failed with {}", f.name))),
            Err(h) => Err(h),
        }
    }

    fn all<'a>(
        &mut self,
        xs: impl Iterator<Item = &'a Value<'l>>,
        t: &DTy,
        labels: LabelSet,
    ) -> Halted<'l, Option<String>>
    where
        'l: 'a,
    {
        for x in xs {
            if let Some(r) = self.conform(x, t, labels)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_found_is_forgotten_with_the_value_and_with_a_change() {
        let (t, mut found) = (TypeId(0), Found::default());
        let mut fields = Rc::new(vec![Value::Int(1)]);
        found.keep(t, 0, &fields);
        assert!(found.has(t, 0, &fields) && found.has(t, 0, &fields.clone()));
        assert!(!found.has(TypeId(1), 0, &fields) && !found.has(t, 1, &fields));
        // Nobody else has it, so it is changed as it is; and somebody else has it, so a copy is.
        Rc::make_mut(&mut fields)[0] = Value::Int(2);
        assert!(!found.has(t, 0, &fields));
        found.keep(t, 0, &fields);
        let same = fields.clone();
        Rc::make_mut(&mut fields)[0] = Value::Int(3);
        assert!(!found.has(t, 0, &fields) && found.has(t, 0, &same));
        drop(same);
        // No other value gets its place while the entry is there, and entries go when there are many.
        for n in 0..1000 {
            let other = Rc::new(vec![Value::Int(n)]);
            assert!(!found.has(t, 0, &other));
            found.keep(t, 0, &other);
        }
        assert!(found.of.len() <= 65, "{} are kept", found.of.len());
    }
}
