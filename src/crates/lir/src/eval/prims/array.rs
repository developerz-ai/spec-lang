//! `array.*`: a list of a size its type says, so an index outside is no failure that somebody handles.

use super::no_fit;
use crate::eval::machine::Halted;
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    Ok(match (op, a) {
        (Prim::ArrayIndex, [Value::List(xs), Value::Int(i)]) => item(xs, *i, span)?.1.clone(),
        (Prim::ArrayFill, [x, Value::Int(n)]) if let Ok(n) = usize::try_from(*n) => Value::list(vec![x.clone(); n]),
        (Prim::ArrayList, [xs @ Value::List(_)]) => xs.clone(),
        _ => return Err(no_fit(op, span)),
    })
}

/// The item at `i`, and `i` as a place in `xs`.
pub(crate) fn item<'v, 'l>(xs: &'v [Value<'l>], i: i128, span: Span) -> Halted<'l, (usize, &'v Value<'l>)> {
    let place = usize::try_from(i).ok();
    place.and_then(|at| Some((at, xs.get(at)?))).ok_or_else(|| {
        let what = format!("the index {i} is outside of an array of {}", xs.len());
        Diag::error("E-CLAIM", span, what).with_expected(format!("0..<{}", xs.len()), i.to_string()).into()
    })
}
