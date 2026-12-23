//! `map.*`.

use super::no_fit;
use crate::eval::machine::{Halt, Halted, Machine};
use crate::eval::value::Value;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_syntax::Span;
use std::rc::Rc;

impl<'l> Machine<'l> {
    pub(super) fn map_prim(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        Ok(match (op, a) {
            (Prim::MapSize, [V::Map(m)]) => V::Int(m.len() as i128),
            (Prim::MapKeys, [V::Map(m)]) => V::list(m.keys().cloned().collect()),
            (Prim::MapValues, [V::Map(m)]) => V::list(m.values().cloned().collect()),
            (Prim::MapGet, [V::Map(m), k]) => self.option(m.get(k).cloned()),
            (Prim::MapIndex, [V::Map(m), k]) => m.get(k).cloned().ok_or_else(Halt::missing)?,
            (Prim::MapHas, [V::Map(m), k]) => V::Bool(m.contains_key(k)),
            (Prim::MapRemove, [V::Map(m), k]) => {
                let mut m = m.clone();
                Rc::make_mut(&mut m).remove(k);
                V::Map(m)
            }
            _ => return Err(no_fit(op, span)),
        })
    }
}

/// `map.entries`, whose result says which record an entry is.
pub(super) fn entries<'l>(args: &[Value<'l>], ty: &LTy) -> Option<Value<'l>> {
    let ([Value::Map(m)], LTy::List(entry)) = (args, ty) else { return None };
    let LTy::Named(entry) = **entry else { return None };
    let record = |(k, v): (&Value<'l>, &Value<'l>)| Value::Record(entry, Rc::new(vec![k.clone(), v.clone()]));
    Some(Value::list(m.iter().map(record).collect()))
}
