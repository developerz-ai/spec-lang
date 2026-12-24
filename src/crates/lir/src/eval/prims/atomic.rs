//! `atomic.*`. One machine runs here, one step after the other: an atomic place is what it holds, and an order says
//! nothing.

use super::no_fit;
use crate::eval::machine::{Halt, Halted};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;

pub(super) fn apply<'l>(op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
    Ok(match (op, a) {
        (Prim::AtomicNew | Prim::AtomicValue, [x]) | (Prim::AtomicLoad, [x, _]) | (Prim::AtomicStore, [_, x, _]) => {
            x.clone()
        }
        (Prim::AtomicAdd, [Value::Word(w, was), Value::Word(_, n), ..]) => Value::Word(*w, w.wrap(was + n)),
        (Prim::AtomicReplaceIf, [was, old, new, _]) => {
            if was != old {
                return Err(Halt::fail("Changed"));
            }
            new.clone()
        }
        _ => return Err(no_fit(op, span)),
    })
}
