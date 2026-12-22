//! `set.*`.

use super::no_fit;
use crate::eval::machine::{Halted, Machine};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;
use std::rc::Rc;

impl<'l> Machine<'l> {
    pub(super) fn set_prim(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        Ok(match (op, a) {
            (Prim::SetList, [V::Set(s)]) => V::list(s.iter().cloned().collect()),
            (Prim::SetOfList, [V::List(xs)]) => V::Set(Rc::new(xs.iter().cloned().collect())),
            (Prim::SetSize, [V::Set(s)]) => V::Int(s.len() as i128),
            (Prim::SetContains, [V::Set(s), x]) => V::Bool(s.contains(x)),
            (Prim::SetUnion, [V::Set(x), V::Set(y)]) => V::Set(Rc::new(x.union(y).cloned().collect())),
            (Prim::SetDifference, [V::Set(x), V::Set(y)]) => V::Set(Rc::new(x.difference(y).cloned().collect())),
            (Prim::SetInsert, [V::Set(s), x]) => {
                let mut s = s.clone();
                Rc::make_mut(&mut s).insert(x.clone());
                V::Set(s)
            }
            (Prim::SetRemove, [V::Set(s), x]) => {
                let mut s = s.clone();
                Rc::make_mut(&mut s).remove(x);
                V::Set(s)
            }
            _ => return Err(no_fit(op, span)),
        })
    }
}
