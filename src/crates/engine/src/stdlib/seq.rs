//! What List, Set and range share: methods over their elements in order.

use super::{Args, wrong_args};
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::eval::with_unit;
use crate::interp::Interp;
use crate::value::{Dec, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{Dim, F64, Ratio};
use spec_lang_ir::{BinOp, Expr};
use spec_lang_syntax::Span;
use spec_lang_types::Type;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Which collection a sequence method was called on: `map` of a `Set` is a `Set`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seq {
    List,
    Set,
    Range,
}

impl Interp<'_> {
    fn rebuild(&self, kind: Seq, items: Vec<Value>) -> Value {
        match kind {
            Seq::Set => Value::Set(Rc::new(items.into_iter().collect::<BTreeSet<_>>())),
            Seq::List | Seq::Range => Value::list(items),
        }
    }

    /// Apply a predicate and require a Bool.
    fn holds(&mut self, f: &Value, arg: Value, span: Span) -> Halted<bool> {
        let r = self.apply(f, [arg], span)?;
        self.truth(r, span)
    }

    fn truth(&self, v: Value, span: Span) -> Halted<bool> {
        match v {
            Value::Bool(b) => Ok(b),
            other => Err(self.not_bool(&other, span)),
        }
    }

    /// `call`: a `sum` of what `v` holds. That of no items is zero, of the type the call has.
    pub(crate) fn sum(&mut self, v: &Value, args: &Args, call: &Expr) -> Halted<Value> {
        let span = call.span;
        let f = match args.as_slice() {
            [] | [None] => None,
            [Some(f @ Value::Func(_))] => Some(f),
            _ => return Err(wrong_args(span, "sum", "at most one function")),
        };
        let mut total = match self.typed.ty(call) {
            Some(Type::Time) => Value::Time(0),
            Some(Type::Float(unit)) => return self.sum_of_floats(v, f, unit, span),
            Some(Type::Decimal(scale, unit)) => {
                with_unit(Value::Dec(Dec { value: Ratio::ZERO, scale: scale.digits(unit) }), unit)
            }
            _ => Value::Int(0),
        };
        let is_exact = matches!(self.typed.ty(call), Some(Type::Decimal(scale, unit)) if scale.digits(unit).is_none());
        let mut fractions = Vec::new();
        for x in self.items(v.clone(), span)? {
            let x = match f {
                Some(f) => self.apply(f, vec![x], span)?,
                None => x,
            };
            // Fractions are added when all of them are there, as floats are.
            if is_exact {
                fractions.push(x);
            } else {
                total = self.arith(BinOp::Add, total, x, span)?;
            }
        }
        fractions.into_iter().try_fold(total, |total, x| self.arith(BinOp::Add, total, x, span))
    }

    /// Of floats the order of the additions shows: it is one fixed tree.
    fn sum_of_floats(&mut self, v: &Value, f: Option<&Value>, unit: &Dim, span: Span) -> Halted<Value> {
        let mut floats = Vec::new();
        for x in self.items(v.clone(), span)? {
            let x = match f {
                Some(f) => self.apply(f, vec![x], span)?,
                None => x,
            };
            let number = if let Value::Qty(x, _) = &x { x } else { &x };
            let Value::Float(x) = number else {
                return Err(Diag::error("E-TYPE-MISMATCH", span, "`sum` adds numbers of one type")
                    .with_expected("a Float", show(self.prog, &x))
                    .into());
            };
            floats.push(*x);
        }
        Ok(with_unit(Value::Float(F64::sum(&floats)), unit))
    }

    pub(crate) fn seq_method(
        &mut self,
        kind: Seq,
        items: &[Value],
        name: &str,
        args: Args,
        span: Span,
    ) -> Halted<Option<Value>> {
        let given: Vec<&Value> = args.iter().flatten().collect();
        let f = args.first().cloned().flatten();
        let one_fn = |what: &str| {
            f.clone().filter(|v| matches!(v, Value::Func(_))).ok_or_else(|| wrong_args(span, what, "one function"))
        };
        let v = match name {
            "filter" => {
                let f = one_fn(name)?;
                let mut out = Vec::new();
                for x in items {
                    if self.holds(&f, x.clone(), span)? {
                        out.push(x.clone());
                    }
                }
                self.rebuild(kind, out)
            }
            "map" => {
                let f = one_fn(name)?;
                let mut out = Vec::new();
                for x in items {
                    out.push(self.apply(&f, [x.clone()], span)?);
                }
                self.rebuild(kind, out)
            }
            "flat_map" => {
                let f = one_fn(name)?;
                let mut out = Vec::new();
                for x in items {
                    match self.apply(&f, [x.clone()], span)? {
                        Value::List(ys) => out.extend(ys.iter().cloned()),
                        other => {
                            return Err(Diag::error(
                                "E-TYPE-MISMATCH",
                                span,
                                "`flat_map` needs a function giving a List",
                            )
                            .with_expected("List", show(self.prog, &other))
                            .into());
                        }
                    }
                }
                Value::list(out)
            }
            "fold" => {
                let [start, f] = given.as_slice() else {
                    return Err(wrong_args(span, name, "a start value and a function"));
                };
                let mut acc = (*start).clone();
                for x in items {
                    acc = self.apply(f, [acc, x.clone()], span)?;
                }
                acc
            }
            "all" | "any" => {
                let f = one_fn(name)?;
                let want = name == "any";
                for (i, x) in items.iter().enumerate() {
                    if self.holds(&f, x.clone(), span)? == want {
                        self.stopped = i;
                        return Ok(Some(Value::Bool(want)));
                    }
                }
                Value::Bool(!want)
            }
            "find" | "position" => {
                let f = one_fn(name)?;
                for (i, x) in items.iter().enumerate() {
                    if self.holds(&f, x.clone(), span)? {
                        let found = if name == "find" { x.clone() } else { Value::Int(i as i128) };
                        return Ok(Some(self.option(Some(found))));
                    }
                }
                self.option(None)
            }
            "min" | "max" => {
                let mut best: Option<(Value, &Value)> = None;
                for x in items {
                    let k = match &f {
                        Some(f) => self.apply(f, [x.clone()], span)?,
                        None => x.clone(),
                    };
                    let better = match &best {
                        None => true,
                        Some((bk, _)) => {
                            if name == "min" {
                                k < *bk
                            } else {
                                k > *bk
                            }
                        }
                    };
                    if better {
                        best = Some((k, x));
                    }
                }
                best.map(|(_, x)| x.clone()).ok_or_else(Halt::missing)?
            }
            "contains" => match given.as_slice() {
                [x] => Value::Bool(items.contains(x)),
                _ => return Err(wrong_args(span, name, "one value")),
            },
            "distinct" => {
                let mut seen = BTreeSet::new();
                Value::list(items.iter().filter(|x| seen.insert(*x)).cloned().collect())
            }
            "sort" => {
                let desc = match args.get(1).and_then(Option::as_ref) {
                    None | Some(Value::Bool(false)) => false,
                    Some(Value::Bool(true)) => true,
                    Some(_) => return Err(wrong_args(span, name, "`desc: Bool`")),
                };
                let mut keyed = Vec::new();
                for x in items {
                    let k = match &f {
                        Some(f) => self.apply(f, [x.clone()], span)?,
                        None => x.clone(),
                    };
                    self.need_comparable(&k, span)?;
                    keyed.push((k, x));
                }
                keyed.sort_by(|a, b| if desc { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
                Value::list(keyed.into_iter().map(|(_, x)| x.clone()).collect())
            }
            "reversed" if args.is_empty() => Value::list(items.iter().rev().cloned().collect()),
            "take" | "drop" => match given.as_slice() {
                [Value::Int(n)] if *n >= 0 => {
                    let n = usize::try_from(*n).unwrap_or(usize::MAX);
                    let out: Vec<Value> = if name == "take" {
                        items.iter().take(n).cloned().collect()
                    } else {
                        items.iter().skip(n).cloned().collect()
                    };
                    self.rebuild(if kind == Seq::Set { Seq::List } else { kind }, out)
                }
                _ => return Err(wrong_args(span, name, "one Int, at least 0")),
            },
            "zip" => match given.as_slice() {
                [Value::List(ys)] if ys.len() == items.len() => Value::list(
                    items
                        .iter()
                        .zip(ys.iter())
                        .map(|(a, b)| Value::Tuple(Rc::new(vec![a.clone(), b.clone()])))
                        .collect(),
                ),
                [Value::List(_)] => return Err(Halt::fail("Uneven")),
                _ => return Err(wrong_args(span, name, "one List")),
            },
            "group_by" => {
                let f = one_fn(name)?;
                let mut groups: BTreeMap<Value, Vec<Value>> = BTreeMap::new();
                for x in items {
                    let k = self.apply(&f, [x.clone()], span)?;
                    self.need_comparable(&k, span)?;
                    groups.entry(k).or_default().push(x.clone());
                }
                Value::Map(Rc::new(groups.into_iter().map(|(k, v)| (k, Value::list(v))).collect()))
            }
            "get" if kind == Seq::List => self.list_get(items, name, &given, span)?,
            "join" if kind == Seq::List => self.list_join(items, name, &given, span)?,
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
}
