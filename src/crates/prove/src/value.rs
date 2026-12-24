//! Values without their types, as the terms have them, and the evaluator's values as these and back. **Trusted**, with
//! `encode`: a constant enters the terms here.

use crate::sorts::Sorts;
use crate::term::{Made, Terms};
use spec_lang_ir::{ERR_TAG, NONE_TAG, OK_TAG, SOME_TAG};
use spec_lang_lir::eval::value::{Bounds, Failure, Value};
use spec_lang_lir::{LTy, TypeDef};
use spec_lang_proof::{ConId, Fault, Op, Sort, SortId, TermId};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What a term is worth.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Val {
    Bool(bool),
    Int(i128),
    Text(Rc<str>),
    Data(ConId, Rc<Vec<Val>>),
    Map(Rc<BTreeMap<Val, Val>>),
    Seq(Rc<Vec<Val>>),
}

impl Val {
    pub fn seq(items: Vec<Val>) -> Val {
        Val::Seq(Rc::new(items))
    }
}

/// A value of the type `t`, or `None` when no term stands for such a value.
pub fn val(sorts: &mut Sorts<'_>, terms: &mut Terms, v: &Value<'_>, t: &LTy) -> Made<Option<Val>> {
    let bare = t.bare().clone();
    let all = |terms: &mut Terms, sorts: &mut Sorts<'_>, xs: &[Value<'_>], ts: &[&LTy]| -> Made<Option<Vec<Val>>> {
        let mut out = Vec::with_capacity(xs.len());
        for (x, t) in xs.iter().zip(ts) {
            let Some(v) = val(sorts, terms, x, t)? else { return Ok(None) };
            out.push(v);
        }
        Ok((out.len() == xs.len()).then_some(out))
    };
    Ok(match (&v.bare(), &bare) {
        (_, LTy::Atomic(of)) => return val(sorts, terms, v, of),
        (Value::Bool(b), LTy::Bool) => Some(Val::Bool(*b)),
        (Value::Int(n), LTy::Int) => Some(Val::Int(*n)),
        (Value::Text(s), LTy::Text) => Some(Val::Text(s.clone())),
        (Value::Bytes(b), LTy::Bytes) => Some(Val::seq(b.iter().map(|b| Val::Int((*b).into())).collect())),
        (Value::Unit, LTy::Unit) => Some(Val::Data(sorts.con(terms, &bare, 0)?, Rc::default())),
        (Value::List(xs), LTy::List(e) | LTy::Array(e, _)) => {
            all(terms, sorts, xs, &vec![&**e; xs.len()])?.map(Val::seq)
        }
        (Value::Set(xs), LTy::Set(e)) => {
            let xs: Vec<Value<'_>> = xs.iter().cloned().collect();
            let unit = Val::Data(sorts.con(terms, &LTy::Unit, 0)?, Rc::default());
            let keys = all(terms, sorts, &xs, &vec![&**e; xs.len()])?;
            keys.map(|ks| Val::Map(Rc::new(ks.into_iter().map(|k| (k, unit.clone())).collect())))
        }
        (Value::Map(m), LTy::Map(k, v)) => {
            let keys: Vec<Value<'_>> = m.keys().cloned().collect();
            let values: Vec<Value<'_>> = m.values().cloned().collect();
            let keys = all(terms, sorts, &keys, &vec![&**k; m.len()])?;
            let values = all(terms, sorts, &values, &vec![&**v; m.len()])?;
            keys.zip(values).map(|(k, v)| Val::Map(Rc::new(k.into_iter().zip(v).collect())))
        }
        (Value::Tuple(xs), LTy::Tuple(ts)) => {
            let con = sorts.con(terms, &bare, 0)?;
            all(terms, sorts, xs, &ts.iter().collect::<Vec<_>>())?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Range(of), LTy::Range(x)) => {
            let con = sorts.con(terms, &bare, 0)?;
            let ends = [of.lo.clone(), of.hi.clone(), Value::Bool(of.inclusive)];
            all(terms, sorts, &ends, &[&**x, &**x, &LTy::Bool])?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Record(t, xs), LTy::Named(u)) if t == u => {
            let TypeDef::Record { fields } = &sorts.lir.ty(*t).def else { return Ok(None) };
            let con = sorts.con(terms, &bare, 0)?;
            let of: Vec<&LTy> = fields.iter().map(|f| &f.ty).collect();
            all(terms, sorts, xs, &of)?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Variant(_, tag, xs), LTy::Option(x)) => {
            let con = sorts.con(terms, &bare, *tag)?;
            all(terms, sorts, xs, &[&**x])?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Variant(_, tag, xs), LTy::Outcome(x)) => {
            let con = sorts.con(terms, &bare, *tag)?;
            let of = if *tag == OK_TAG { &**x } else { &LTy::Failure };
            all(terms, sorts, xs, &[of])?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Variant(t, tag, xs), LTy::Named(u)) if t == u => {
            let TypeDef::Sum { variants } = &sorts.lir.ty(*t).def else { return Ok(None) };
            let Some(variant) = variants.get(*tag as usize) else { return Ok(None) };
            let con = sorts.con(terms, &bare, *tag)?;
            let of: Vec<&LTy> = variant.fields.iter().map(|f| &f.ty).collect();
            all(terms, sorts, xs, &of)?.map(|xs| Val::Data(con, Rc::new(xs)))
        }
        (Value::Failure(f), LTy::Failure) => {
            let named: Vec<(ConId, Vec<LTy>)> =
                sorts.failures_named(&f.name).into_iter().map(|(c, ts)| (c, ts.to_vec())).collect();
            for (con, types) in named {
                if types.len() == f.data.len()
                    && let Some(xs) = all(terms, sorts, &f.data, &types.iter().collect::<Vec<_>>())?
                {
                    return Ok(Some(Val::Data(con, Rc::new(xs))));
                }
            }
            None
        }
        _ => None,
    })
}

/// The evaluator's value of a type for one without. `None` when it is not of the type.
pub fn value<'l>(sorts: &mut Sorts<'l>, terms: &mut Terms, v: &Val, t: &LTy) -> Made<Option<Value<'l>>> {
    fn all<'l>(sorts: &mut Sorts<'l>, terms: &mut Terms, xs: &[Val], ts: &[LTy]) -> Made<Option<Vec<Value<'l>>>> {
        let mut out = Vec::with_capacity(xs.len());
        for (x, t) in xs.iter().zip(ts) {
            let Some(v) = value(sorts, terms, x, t)? else { return Ok(None) };
            out.push(v);
        }
        Ok((out.len() == ts.len()).then_some(out))
    }
    let lir = sorts.lir;
    Ok(match (v, t) {
        (_, LTy::Atomic(of)) => return value(sorts, terms, v, of),
        (Val::Bool(b), LTy::Bool) => Some(Value::Bool(*b)),
        (Val::Int(n), t) if *t.bare() == LTy::Int => Value::Int(*n).dressed(t),
        (Val::Text(s), t) if *t.bare() == LTy::Text => Value::Text(s.clone()).dressed(t),
        (Val::Data(..), LTy::Unit) => Some(Value::Unit),
        (Val::Seq(xs), LTy::Bytes) => {
            let byte = |x: &Val| if let Val::Int(n) = x { u8::try_from(*n).ok() } else { None };
            xs.iter().map(byte).collect::<Option<Vec<u8>>>().map(|b| Value::Bytes(b.into()))
        }
        (Val::Seq(xs), LTy::List(e) | LTy::Array(e, _)) => {
            all(sorts, terms, xs, &vec![(**e).clone(); xs.len()])?.map(Value::list)
        }
        (Val::Map(m), LTy::Set(e)) => {
            let keys: Vec<Val> = m.keys().cloned().collect();
            let keys = all(sorts, terms, &keys, &vec![(**e).clone(); m.len()])?;
            keys.map(|k| Value::Set(Rc::new(k.into_iter().collect::<BTreeSet<_>>())))
        }
        (Val::Map(m), LTy::Map(k, e)) => {
            let (keys, values): (Vec<Val>, Vec<Val>) = m.iter().map(|(k, v)| (k.clone(), v.clone())).unzip();
            let keys = all(sorts, terms, &keys, &vec![(**k).clone(); m.len()])?;
            let values = all(sorts, terms, &values, &vec![(**e).clone(); m.len()])?;
            keys.zip(values).map(|(k, v)| Value::Map(Rc::new(k.into_iter().zip(v).collect())))
        }
        (Val::Data(_, xs), LTy::Tuple(ts)) => all(sorts, terms, xs, ts)?.map(|xs| Value::Tuple(Rc::new(xs))),
        (Val::Data(_, xs), LTy::Range(x)) => {
            let ends = all(sorts, terms, xs, &[(**x).clone(), (**x).clone(), LTy::Bool])?;
            ends.and_then(|ends| match <[Value<'l>; 3]>::try_from(ends) {
                Ok([lo, hi, Value::Bool(inclusive)]) => Some(Value::Range(Rc::new(Bounds { lo, hi, inclusive }))),
                _ => None,
            })
        }
        (Val::Data(con, xs), LTy::Option(x)) => {
            let some = sorts.con(terms, t, SOME_TAG)? == *con;
            let of = if some { vec![(**x).clone()] } else { Vec::new() };
            let tag = if some { SOME_TAG } else { NONE_TAG };
            all(sorts, terms, xs, &of)?.map(|xs| Value::Variant(lir.option_type, tag, Rc::new(xs)))
        }
        (Val::Data(con, xs), LTy::Outcome(x)) => {
            let ok = sorts.con(terms, t, OK_TAG)? == *con;
            let of = if ok { (**x).clone() } else { LTy::Failure };
            let tag = if ok { OK_TAG } else { ERR_TAG };
            all(sorts, terms, xs, &[of])?.map(|xs| Value::Variant(lir.result_type, tag, Rc::new(xs)))
        }
        (Val::Data(con, xs), LTy::Failure) => {
            let Some((name, types)) = sorts.failure_of(*con).map(|(n, ts)| (n.to_string(), ts.to_vec())) else {
                return Ok(None);
            };
            all(sorts, terms, xs, &types)?.map(|data| Value::Failure(Rc::new(Failure { name, data })))
        }
        (Val::Data(con, xs), LTy::Named(id)) => match &lir.ty(*id).def {
            TypeDef::Record { fields } => {
                let of: Vec<LTy> = fields.iter().map(|f| f.ty.clone()).collect();
                all(sorts, terms, xs, &of)?.map(|xs| Value::Record(*id, Rc::new(xs)))
            }
            TypeDef::Sum { variants } => {
                for (tag, variant) in (0..).zip(variants) {
                    if sorts.con(terms, t, tag)? == *con {
                        let of: Vec<LTy> = variant.fields.iter().map(|f| f.ty.clone()).collect();
                        return Ok(all(sorts, terms, xs, &of)?.map(|xs| Value::Variant(*id, tag, Rc::new(xs))));
                    }
                }
                None
            }
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => None,
        },
        _ => None,
    })
}

/// The term that is this value of the sort.
pub fn quote(sorts: &mut Sorts<'_>, terms: &mut Terms, v: &Val, sort: SortId) -> Made {
    match v {
        Val::Bool(b) => Ok(terms.truth(*b)),
        Val::Int(n) => terms.int(*n),
        Val::Text(t) => sorts.literal(terms, t),
        Val::Data(con, xs) => {
            let of = terms.bank.fields_of(*con)?.to_vec();
            let mut fields = Vec::new();
            for (x, s) in xs.iter().zip(of) {
                fields.push(quote(sorts, terms, x, s)?);
            }
            terms.con(*con, &fields)
        }
        Val::Map(m) => {
            let Sort::Map(k, e) = *terms.bank.sort_at(sort)? else { return Err(Fault::IllSorted) };
            let mut map = terms.empty(sort)?;
            for (key, x) in m.iter() {
                let (key, x) = (quote(sorts, terms, key, k)?, quote(sorts, terms, x, e)?);
                map = terms.store(map, key, x)?;
            }
            Ok(map)
        }
        Val::Seq(xs) => {
            let Sort::Seq(e) = *terms.bank.sort_at(sort)? else { return Err(Fault::IllSorted) };
            let mut seq = terms.empty(sort)?;
            for x in xs.iter() {
                let x = quote(sorts, terms, x, e)?;
                seq = terms.push(seq, x)?;
            }
            Ok(seq)
        }
    }
}

/// The value of a term made of constants only.
pub fn ground(sorts: &Sorts<'_>, terms: &Terms, t: TermId) -> Option<Val> {
    let term = terms.op(t).ok()?;
    let arg = |i: usize| ground(sorts, terms, term.args[i]);
    Some(match &term.op {
        Op::True => Val::Bool(true),
        Op::False => Val::Bool(false),
        Op::Int(n) => Val::Int(*n),
        Op::Lit(n, s) if *s == sorts.text => Val::Text(Rc::from(sorts.text_of(*n)?)),
        Op::Con(c) => {
            let fields: Option<Vec<Val>> = (0..term.args.len()).map(arg).collect();
            Val::Data(*c, Rc::new(fields?))
        }
        Op::Empty(s) => match terms.bank.sort_at(*s).ok()? {
            Sort::Map(..) => Val::Map(Rc::default()),
            _ => Val::Seq(Rc::default()),
        },
        Op::Store => {
            let (Val::Map(m), k, v) = (arg(0)?, arg(1)?, arg(2)?) else { return None };
            let mut m = Rc::unwrap_or_clone(m);
            m.insert(k, v);
            Val::Map(Rc::new(m))
        }
        Op::Push => {
            let (Val::Seq(s), x) = (arg(0)?, arg(1)?) else { return None };
            let mut s = Rc::unwrap_or_clone(s);
            s.push(x);
            Val::Seq(Rc::new(s))
        }
        _ => return None,
    })
}
