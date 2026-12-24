//! What List, Set and range share: methods over their elements in order.

use super::each::Way;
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
use std::collections::BTreeSet;
use std::rc::Rc;

/// Which collection a sequence method was called on: `map` of a `Set` is a `Set`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seq {
    List,
    Set,
    Range,
}

impl Interp<'_> {
    pub(super) fn rebuild(&self, kind: Seq, items: Vec<Value>) -> Value {
        match kind {
            Seq::Set => Value::Set(Rc::new(items.into_iter().collect::<BTreeSet<_>>())),
            Seq::List | Seq::Range => Value::list(items),
        }
    }

    pub(super) fn truth(&self, v: Value, span: Span) -> Halted<bool> {
        match v {
            Value::Bool(b) => Ok(b),
            other => Err(self.not_bool(&other, span)),
        }
    }

    /// `call`: a `sum` of what `f` gives of each item. That of no items is zero, of the type the call has.
    pub(super) fn sum(
        &mut self,
        items: impl ExactSizeIterator<Item = Value>,
        call: &Expr,
        f: &mut dyn FnMut(&mut Self, Value) -> Halted<Value>,
    ) -> Halted<Value> {
        let span = call.span;
        let mut total = match self.typed.ty(call) {
            Some(Type::Time) => Value::Time(0),
            Some(Type::Float(unit)) => return self.sum_of_floats(items, unit, span, f),
            Some(Type::Decimal(scale, unit)) => {
                with_unit(Value::Dec(Dec { value: Ratio::ZERO, scale: scale.digits(unit) }), unit)
            }
            _ => Value::Int(0),
        };
        let is_exact = matches!(self.typed.ty(call), Some(Type::Decimal(scale, unit)) if scale.digits(unit).is_none());
        let mut fractions = Vec::new();
        for x in items {
            let x = f(self, x)?;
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
    fn sum_of_floats(
        &mut self,
        items: impl ExactSizeIterator<Item = Value>,
        unit: &Dim,
        span: Span,
        f: &mut dyn FnMut(&mut Self, Value) -> Halted<Value>,
    ) -> Halted<Value> {
        let mut floats = Vec::with_capacity(items.len());
        for x in items {
            let x = f(self, x)?;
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

    /// What `f` makes of the start value and one item after another.
    pub(super) fn fold(&mut self, items: impl Iterator<Item = Value>, args: &Args, span: Span) -> Halted<Value> {
        let [Some(start), Some(f)] = args.as_slice() else {
            return Err(wrong_args(span, "fold", "a start value and a function"));
        };
        let mut acc = start.clone();
        for x in items {
            acc = self.apply(f, [acc, x], span)?;
        }
        Ok(acc)
    }

    pub(crate) fn seq_method(
        &mut self,
        kind: Seq,
        items: &[Value],
        name: &str,
        args: Args,
        call: &Expr,
    ) -> Halted<Option<Value>> {
        let span = call.span;
        let given: Vec<&Value> = args.iter().flatten().collect();
        if let Some(way) = Way::of(name) {
            let f = match (way, args.as_slice()) {
                (Way::Sum | Way::Min | Way::Max, [] | [None]) => None,
                (Way::Sum, [Some(f @ Value::Func(_))]) => Some(f),
                (Way::Sum, _) => return Err(wrong_args(span, name, "at most one function")),
                (_, [Some(f @ Value::Func(_)), ..]) => Some(f),
                _ => return Err(wrong_args(span, name, "one function")),
            };
            let asks = &mut |it: &mut Self, x| match f {
                Some(f) => it.apply(f, [x], span),
                None => Ok(x),
            };
            return self.of_each(kind, items.iter().cloned(), way, call, asks).map(Some);
        }
        let v = match name {
            "fold" => self.fold(items.iter().cloned(), &args, span)?,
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
                let by = args.first().and_then(Option::as_ref);
                let mut keyed = Vec::new();
                for x in items {
                    let k = match by {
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
                    items.iter().zip(ys.iter()).map(|(a, b)| Value::Tuple(Rc::new([a.clone(), b.clone()]))).collect(),
                ),
                [Value::List(_)] => return Err(Halt::fail("Uneven")),
                _ => return Err(wrong_args(span, name, "one List")),
            },
            "get" if kind == Seq::List => self.list_get(items, name, &given, span)?,
            "join" if kind == Seq::List => self.list_join(items, name, &given, span)?,
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
}
