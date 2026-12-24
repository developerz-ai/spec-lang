//! The values a draw may take again because they are there already: in the world, in the call that led to it, in the
//! constants the check reaches. `under` are the labels of the place that is drawn for: what has another is not there.

use super::numbers::{Number, is_number};
use super::value::{Event, Value};
use crate::program::{Field, LabelKind, Lir, StateRole, TypeDef, set_of};
use crate::ty::DTy;
use spec_lang_ir::LabelSet;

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
    fn each(&self, lir: &Lir, under: LabelSet, f: &mut dyn FnMut(&DTy, &'w Value<'l>)) {
        if let Some(call) = self.call {
            let args = lir.rule(call.rule).params.iter().zip(&call.args);
            args.for_each(|(p, v)| each(lir, under, (&p.labels, &p.check), v, f));
        }
        if let Some(world) = self.world {
            // Who owns what, and what a device says, are no values that a program has.
            let states = lir.states.iter().zip(world).filter(|(s, _)| s.role == StateRole::Program);
            states.for_each(|(s, v)| each(lir, under, (&s.info.labels, &s.check), v, f));
        }
    }

    /// Those that stand at exactly the type `ty`.
    pub fn of(&self, lir: &Lir, under: LabelSet, ty: &DTy) -> Vec<&'w Value<'l>> {
        let mut out = Vec::new();
        self.each(lir, under, &mut |t, v| {
            if t == ty {
                out.push(v);
            }
        });
        out
    }

    pub fn numbers<N: Number>(&self, lir: &Lir, under: LabelSet) -> Vec<N> {
        let mut out = Vec::new();
        self.each(lir, under, &mut |t, v| {
            if is_number(t) {
                out.extend(N::of(v));
            }
        });
        out
    }

    pub fn texts(&self, lir: &Lir, under: LabelSet) -> Vec<&'w str> {
        let mut out = Vec::new();
        self.each(lir, under, &mut |t, v| {
            if let (DTy::Text, Value::Text(x)) = (t, v) {
                out.push(&**x);
            }
        });
        out
    }
}

/// `v`, in a place with these labels and of this type, then everything it holds, in order.
pub fn each<'v, 'l>(
    lir: &Lir,
    under: LabelSet,
    (labels, ty): (&[LabelKind], &DTy),
    v: &'v Value<'l>,
    f: &mut dyn FnMut(&DTy, &'v Value<'l>),
) {
    if !set_of(labels).within(under) {
        return;
    }
    f(ty, v);
    let mut part = |ty: &DTy, x: &'v Value<'l>| each(lir, under, (&[], ty), x, f);
    match (ty, v) {
        (DTy::Where(t, _) | DTy::Len { of: t, .. } | DTy::Atomic(t), v) => part(t, v),
        (DTy::Option(t), Value::Variant(_, _, xs)) => xs.iter().for_each(|x| part(t, x)),
        (DTy::List(t) | DTy::Array(t, _), Value::List(xs)) => xs.iter().for_each(|x| part(t, x)),
        (DTy::Set(t), Value::Set(xs)) => xs.iter().for_each(|x| part(t, x)),
        (DTy::Map(k, t), Value::Map(m)) => m.iter().for_each(|(key, x)| {
            part(k, key);
            part(t, x);
        }),
        (DTy::Tuple(ts), Value::Tuple(xs)) => ts.iter().zip(xs.iter()).for_each(|(t, x)| part(t, x)),
        (DTy::Named(t), v) => {
            let mut parts = |fields: &[Field], xs: &'v [Value<'l>]| {
                fields.iter().zip(xs).for_each(|(p, x)| each(lir, under, (&p.labels, &p.check), x, f));
            };
            match (&lir.ty(*t).def, v) {
                (TypeDef::Alias { of }, v) => each(lir, under, (&[], of), v, f),
                (TypeDef::Record { fields }, Value::Record(_, xs)) => parts(fields, xs),
                (TypeDef::Sum { variants }, Value::Variant(_, tag, xs)) => {
                    parts(variants.get(*tag as usize).map_or(&[][..], |v| &v.fields), xs);
                }
                _ => {}
            }
        }
        _ => {}
    }
}
