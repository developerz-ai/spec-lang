//! The values a draw may take again because they are there already: in the world, in the call that led to it, in the
//! constants the check reaches.

use super::numbers::{Number, is_number};
use super::value::{Event, Value};
use crate::program::{Lir, TypeDef};
use crate::ty::DTy;

/// Where a draw stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around<'w, 'l> {
    /// The call that led to the world.
    pub call: Option<&'w Event<'l>>,
    /// The states of the world.
    pub world: Option<&'w [Value<'l>]>,
}

impl<'w, 'l> Around<'w, 'l> {
    pub fn world(world: &'w [Value<'l>]) -> Self {
        Around { call: None, world: Some(world) }
    }

    /// Every value here with the type it stands at: the arguments of the call, then the states, a value before its parts.
    fn each(&self, lir: &Lir, f: &mut dyn FnMut(&DTy, &'w Value<'l>)) {
        if let Some(call) = self.call {
            lir.rule(call.rule).params.iter().zip(&call.args).for_each(|(p, v)| each(lir, &p.check, v, f));
        }
        if let Some(world) = self.world {
            lir.states.iter().zip(world).for_each(|(s, v)| each(lir, &s.check, v, f));
        }
    }

    /// Those that stand at exactly the type `ty`.
    pub fn of(&self, lir: &Lir, ty: &DTy) -> Vec<&'w Value<'l>> {
        let mut out = Vec::new();
        self.each(lir, &mut |t, v| {
            if t == ty {
                out.push(v);
            }
        });
        out
    }

    pub fn numbers<N: Number>(&self, lir: &Lir) -> Vec<N> {
        let mut out = Vec::new();
        self.each(lir, &mut |t, v| {
            if is_number(t) {
                out.extend(N::of(v));
            }
        });
        out
    }

    pub fn texts(&self, lir: &Lir) -> Vec<&'w str> {
        let mut out = Vec::new();
        self.each(lir, &mut |t, v| {
            if let (DTy::Text, Value::Text(x)) = (t, v) {
                out.push(&**x);
            }
        });
        out
    }
}

/// `v`, which stands at `ty`, then everything it holds, in order.
pub fn each<'v, 'l>(lir: &Lir, ty: &DTy, v: &'v Value<'l>, f: &mut dyn FnMut(&DTy, &'v Value<'l>)) {
    f(ty, v);
    match (ty, v) {
        (DTy::Where(t, _) | DTy::Len { of: t, .. }, v) => each(lir, t, v, f),
        (DTy::Option(t), Value::Variant(_, _, xs)) => xs.iter().for_each(|x| each(lir, t, x, f)),
        (DTy::List(t), Value::List(xs)) => xs.iter().for_each(|x| each(lir, t, x, f)),
        (DTy::Set(t), Value::Set(xs)) => xs.iter().for_each(|x| each(lir, t, x, f)),
        (DTy::Map(k, t), Value::Map(m)) => m.iter().for_each(|(key, x)| {
            each(lir, k, key, f);
            each(lir, t, x, f);
        }),
        (DTy::Tuple(ts), Value::Tuple(xs)) => ts.iter().zip(xs.iter()).for_each(|(t, x)| each(lir, t, x, f)),
        (DTy::Named(t), v) => match (&lir.ty(*t).def, v) {
            (TypeDef::Alias { of }, v) => each(lir, of, v, f),
            (TypeDef::Record { fields }, Value::Record(_, xs)) => {
                fields.iter().zip(xs.iter()).for_each(|(p, x)| each(lir, &p.check, x, f));
            }
            (TypeDef::Sum { variants }, Value::Variant(_, tag, xs)) => {
                let fields = variants.get(*tag as usize).map_or(&[][..], |v| &v.fields);
                fields.iter().zip(xs.iter()).for_each(|(p, x)| each(lir, &p.check, x, f));
            }
            _ => {}
        },
        _ => {}
    }
}
