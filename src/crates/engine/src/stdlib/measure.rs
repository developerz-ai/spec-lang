//! Members of the numbers that are no `Int`: machine words, `Decimal`, `Money`, `Float`, `Time`, `Date`, units.

use super::Args;
use crate::error::{Halt, Halted};
use crate::eval::runtime;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::num::{ArithError, Rounding};
use spec_lang_syntax::Span;

impl Interp<'_> {
    pub(super) fn measure_prop(&mut self, v: &Value, name: &str, span: Span) -> Halted<Option<Value>> {
        match v {
            Value::Time(_) => Ok(None),
            _ => Err(Halt::unsupported(span, format!("`.{name}` of a number that is no Int and no Time"))),
        }
    }

    pub(super) fn measure_method(&mut self, v: &Value, name: &str, args: Args, span: Span) -> Halted<Option<Value>> {
        match v {
            Value::Time(t) => self.time_method(*t, name, &args, span),
            _ => Err(Halt::unsupported(span, format!("`.{name}(..)` of a number that is no Int and no Time"))),
        }
    }

    fn time_method(&self, t: i128, name: &str, args: &Args, span: Span) -> Halted<Option<Value>> {
        Ok(match name {
            "div" => match args.as_slice() {
                [Some(Value::Time(b)), Some(mode)] => {
                    self.rounding(mode).map(|mode| quotient(t, *b, mode, span)).transpose()?
                }
                _ => None,
            },
            "abs" if args.is_empty() => {
                let size = t.checked_abs().ok_or_else(|| runtime(span, "a Time beyond 128 bits of nanoseconds"))?;
                Some(Value::Time(size))
            }
            "min" | "max" | "clamp" => match (name, args.as_slice()) {
                ("min", [Some(Value::Time(b))]) => Some(Value::Time(t.min(*b))),
                ("max", [Some(Value::Time(b))]) => Some(Value::Time(t.max(*b))),
                ("clamp", [Some(Value::Time(lo)), Some(Value::Time(hi))]) if lo <= hi => {
                    Some(Value::Time(t.clamp(*lo, *hi)))
                }
                _ => None,
            },
            _ => None,
        })
    }

    /// `n.div(b, floor)` on an `Int`; `None` where the arguments are not those.
    pub(super) fn int_div(&self, n: i128, args: &Args, span: Span) -> Halted<Option<Value>> {
        let [Some(Value::Int(b)), Some(mode)] = args.as_slice() else { return Ok(None) };
        self.rounding(mode).map(|mode| quotient(n, *b, mode, span)).transpose()
    }

    /// What `floor`, `half_even` and the others of `Rounding` stand for.
    fn rounding(&self, v: &Value) -> Option<Rounding> {
        match v {
            Value::Variant(t, tag, _) if *t == self.prog.core.ids.rounding => Rounding::of_tag(*tag),
            _ => None,
        }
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
