//! Members of the numbers that are no `Int`: machine words, `Decimal`, `Money`, `Float`, `Time`, units.

use super::Args;
use super::bytes::bytes_of;
use crate::error::{Halt, Halted};
use crate::eval::{decimal, exact, runtime, too_large, with_unit};
use crate::interp::Interp;
use crate::value::{Dec, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::Expr;
use spec_lang_ir::num::{ArithError, Dim, F64, Num, Ratio, Rounding, Word};
use spec_lang_syntax::Span;
use spec_lang_types::Type;

impl Interp<'_> {
    pub(super) fn measure_prop(&mut self, v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        match v {
            Value::Word(_, n) if name == "int" => Ok(Some(Value::Int(*n))),
            Value::Time(_) | Value::Float(_) | Value::Dec(_) | Value::Word(..) => Ok(None),
            Value::Qty(x, _) => self.measure_prop(x, name, span),
            _ => Err(Halt::unsupported(span, format!("`.{name}` of a number that is no Int and no Time"))),
        }
    }

    pub(super) fn measure_method(&mut self, v: &Value, name: &str, args: Args, call: &Expr) -> Halted<Option<Value>> {
        let span = call.span;
        if let Some(found) = extreme(v, name, &args) {
            return Ok(Some(found));
        }
        match v {
            Value::Word(w, n) => self.word_method(*w, *n, name, &args, span),
            Value::Time(t) => self.time_method(*t, name, &args, span),
            Value::Float(x) => self.float_method(*x, name, &args, span),
            Value::Dec(x) => self.decimal_method(*x, &Dim::NONE, name, &args, call),
            Value::Qty(x, unit) => match **x {
                Value::Dec(x) => self.decimal_method(x, unit, name, &args, call),
                Value::Float(x) => {
                    let found = self.float_method(x, name, &args, span)?;
                    // What the call gives has the unit its type says: half the powers after a square root.
                    let unit = if let Some(Type::Float(unit)) = self.typed.ty(call) { unit } else { &**unit };
                    Ok(found.map(|x| with_unit(x, unit)))
                }
                _ => Err(Halt::unsupported(span, format!("`.{name}(..)` of an Int with a unit"))),
            },
            _ => Err(Halt::unsupported(span, format!("`.{name}(..)` of a number that is no Int and no Time"))),
        }
    }

    fn word_method(&self, w: Word, n: i128, name: &str, args: &Args, span: Span) -> Halted<Option<Value>> {
        // The bits, as a number of 64.
        let low = (n as u64) << (64 - w.bits()) >> (64 - w.bits());
        let count = |n: u32| Some(Value::Int(i128::from(n)));
        Ok(match (name, args.as_slice()) {
            ("div", [Some(Value::Word(v, b)), Some(mode)]) if *v == w => match self.rounding(mode) {
                Some(mode) => match quotient(n, *b, mode, span)? {
                    Value::Int(n) => Some(self.fitting(w, n, span)?),
                    _ => None,
                },
                None => None,
            },
            ("abs", []) => Some(self.fitting(w, n.abs(), span)?),
            ("to_bytes", [Some(e)]) => self.little(e).map(|little| Value::Bytes(bytes_of(w, n, little).into())),
            ("invert", []) => Some(Value::Word(w, w.wrap(!n))),
            ("trailing_zeros", []) => count(low.trailing_zeros().min(w.bits())),
            ("leading_zeros", []) => count(low.leading_zeros() - (64 - w.bits())),
            ("count_ones", []) => count(low.count_ones()),
            _ => None,
        })
    }

    fn time_method(&self, t: i128, name: &str, args: &Args, span: Span) -> Halted<Option<Value>> {
        Ok(match name {
            "div" => match args.as_slice() {
                [Some(Value::Time(b)), Some(mode)] => {
                    self.rounding(mode).map(|mode| quotient(t, *b, mode, span)).transpose()?
                }
                _ => None,
            },
            "abs" if args.is_empty() => t.checked_abs().map(Value::Time),
            _ => None,
        })
    }

    fn float_method(&self, x: F64, name: &str, args: &Args, span: Span) -> Halted<Option<Value>> {
        Ok(match (name, args.as_slice()) {
            ("abs", []) => Some(Value::Float(F64::new(x.get().abs()))),
            ("sqrt", []) => Some(Value::Float(F64::new(x.get().sqrt()))),
            ("round", [Some(mode)]) => {
                self.rounding(mode).map(|mode| exact(x.round(mode), span)).transpose()?.map(Value::Int)
            }
            _ => None,
        })
    }

    /// `call`: what a rounded decimal keeps is what its place takes.
    fn decimal_method(&self, x: Dec, unit: &Dim, name: &str, args: &Args, call: &Expr) -> Halted<Option<Value>> {
        let span = call.span;
        let made = |value, scale| Ok::<_, Halt>(with_unit(decimal(value, scale, span)?, unit));
        Ok(match (name, args.as_slice()) {
            ("abs", []) => {
                let size = if x.value < Ratio::ZERO { Ratio::ZERO.sub(x.value) } else { Ok(x.value) };
                match x.scale {
                    // The least number of units has none, as the least Int has none.
                    Some(_) => made(size, x.scale).ok(),
                    None => Some(made(size, None)?),
                }
            }
            ("round", [Some(mode)]) => match (self.rounding(mode), self.typed.ty(call)) {
                (Some(mode), Some(Type::Decimal(scale, unit))) => match scale.digits(unit) {
                    Some(digits) => Some(made(x.value.rounded(digits, mode), Some(digits))?),
                    None => return Err(runtime(span, "nobody says how many digits to keep")),
                },
                _ => None,
            },
            ("div", [Some(b), Some(mode)]) => match (amount(b), self.rounding(mode)) {
                (Some(b), Some(mode)) => {
                    Some(Value::Int(exact(x.value.div(b).and_then(|times| times.round(0, mode)), span)?))
                }
                _ => None,
            },
            ("split", [Some(Value::Int(n))]) => match x.scale {
                Some(scale) => {
                    let parts = self.split(x.value, scale, *n, span)?;
                    let parts = parts.into_iter().map(|part| made(Ok(part), x.scale)).collect::<Halted<_>>()?;
                    Some(Value::list(parts))
                }
                None => return Err(Halt::unsupported(span, "`split` of a decimal nobody has rounded")),
            },
            _ => None,
        })
    }

    /// `n` parts of `x` that sum to it, each a whole number of its last digit; the first ones take what is left over.
    fn split(&self, x: Ratio, scale: u32, n: i128, span: Span) -> Halted<Vec<Ratio>> {
        if n < 0 {
            return Err(Diag::error("E-CLAIM", span, "a negative number of parts").into());
        }
        if n > 10_000_000 {
            return Err(too_large(span, "more than ten million parts"));
        }
        self.pays_for(u64::try_from(n).unwrap_or(u64::MAX), span)?;
        let units = exact(x.exactly(scale), span)?;
        let each = exact(Rounding::Trunc.div(units, n), span)?;
        let left = units - each * n;
        let digits = i32::try_from(scale).unwrap_or(i32::MAX);
        (0..n)
            .map(|i| {
                exact(
                    Num { scale: digits, ..Num::from(if i < left.abs() { each + left.signum() } else { each }) }
                        .ratio(),
                    span,
                )
            })
            .collect()
    }

    /// `n.div(b, floor)` on an `Int`; `None` where the arguments are not those.
    pub(super) fn int_div(&self, n: i128, args: &Args, span: Span) -> Halted<Option<Value>> {
        let [Some(Value::Int(b)), Some(mode)] = args.as_slice() else { return Ok(None) };
        self.rounding(mode).map(|mode| quotient(n, *b, mode, span)).transpose()
    }

    /// What `floor`, `half_even` and the others of `Rounding` stand for.
    /// Whether `v` is core's `little`; `None` when it is no `Endian`.
    pub(crate) fn little(&self, v: &Value) -> Option<bool> {
        match v {
            Value::Variant(t, tag, _) if *t == self.prog.core.ids.endian => Some(*tag == 0),
            _ => None,
        }
    }

    fn rounding(&self, v: &Value) -> Option<Rounding> {
        match v {
            Value::Variant(t, tag, _) if *t == self.prog.core.ids.rounding => Rounding::of_tag(*tag),
            _ => None,
        }
    }
}

/// `x.min(b)`, `x.max(b)`, `x.clamp(lo, hi)` of numbers of one kind: the first of two equal ones.
fn extreme(x: &Value, name: &str, args: &Args) -> Option<Value> {
    Some(
        match (name, args.as_slice()) {
            ("min", [Some(b)]) => x.min(b),
            ("max", [Some(b)]) => x.max(b),
            ("clamp", [Some(lo), Some(hi)]) if lo <= hi => x.clamp(lo, hi),
            _ => return None,
        }
        .clone(),
    )
}

/// The value of a decimal, whatever its unit.
fn amount(v: &Value) -> Option<Ratio> {
    match v {
        Value::Dec(x) => Some(x.value),
        Value::Qty(x, _) => amount(x),
        _ => None,
    }
}

/// How often `b` goes into `a`, rounded.
fn quotient(a: i128, b: i128, mode: Rounding, span: Span) -> Halted<Value> {
    match mode.div(a, b) {
        Ok(n) => Ok(Value::Int(n)),
        Err(ArithError::DivByZero) => Err(Halt::fail("DivByZero")),
        Err(_) => Err(runtime(span, "an Int beyond 128 bits")),
    }
}
