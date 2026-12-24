//! Whether a value is of a declared type: [`crate::conform`] for values that the program built.

use super::make::Maker;
use super::{Ran, Stop};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{ClaimId, ClaimUse, LabelSet, Ty, TypeDef, TypeId};

/// What is left to ask of a value whose kind is known. One that does not hold is trouble.
pub(super) enum Check {
    /// A whole number between these two.
    Whole(i128, i128),
    /// What `Some` holds, each item, each key and each value, each part.
    Option(Box<Check>),
    Items(Box<Check>),
    Entries(Option<Box<Check>>, Option<Box<Check>>),
    Parts(Vec<Option<Check>>),
    /// Of this type, whose values can hold others of it: whether whoever compares, prints or drops this one comes to an end.
    Nested(TypeId),
    /// What an alias stands for: it is asked one evaluation further inside.
    Inside(Box<Check>),
    /// The base first, `None` where there is nothing to ask of it. The claim is asked one evaluation further inside.
    Claim(Option<Box<Check>>, ClaimId),
    /// The tree asks.
    Tree(Box<(Ty, LabelSet)>),
}

impl Check {
    /// What to ask, and how many evaluations that nests, where the tree does it.
    pub(super) fn of(m: &Maker<'_>, ty: &Ty, labels: LabelSet) -> (Option<Check>, u32) {
        let tree = || (Some(Check::Tree(Box::new((ty.clone(), labels)))), 1);
        let inside = |t: &Ty, around: fn(Box<Check>) -> Check| {
            let (check, more) = Check::of(m, t, labels);
            (check.map(|c| around(Box::new(c))), more + 1)
        };
        match ty {
            Ty::Unit | Ty::Bool | Ty::Int | Ty::Text | Ty::Time => (None, 1),
            Ty::Range(r) if r.base == Ty::Int => match r.whole() {
                Ok((lo, hi)) if r.inclusive => (Some(Check::Whole(lo, hi)), 1),
                Ok((lo, hi)) if hi > i128::MIN => (Some(Check::Whole(lo, hi - 1)), 1),
                _ => tree(),
            },
            Ty::Option(t) => inside(t, Check::Option),
            Ty::List(t) => inside(t, Check::Items),
            Ty::Set(t) => inside(t, Check::Items),
            Ty::Map(k, t) => {
                let ((keys, inside_keys), (values, inside_values)) = (Check::of(m, k, labels), Check::of(m, t, labels));
                let asks = keys.is_some() || values.is_some();
                let entries = asks.then(|| Check::Entries(keys.map(Box::new), values.map(Box::new)));
                (entries, inside_keys.max(inside_values) + 1)
            }
            Ty::Tuple(ts) => {
                let (parts, more): (Vec<_>, Vec<_>) = ts.iter().map(|t| Check::of(m, t, labels)).unzip();
                let more = more.into_iter().max().unwrap_or(0) + 1;
                (parts.iter().any(Option::is_some).then_some(Check::Parts(parts)), more)
            }
            Ty::Where(base, claim) if claim.args.is_empty() => {
                let (base, more) = Check::of(m, base, labels);
                (Some(Check::Claim(base.map(Box::new), claim.id)), more + 1)
            }
            Ty::Named(t, args) if args.is_empty() => match &m.prog.ty(*t).def {
                TypeDef::Record(_) | TypeDef::Sum(_) => (m.shapes.nests(*t).then_some(Check::Nested(*t)), 1),
                TypeDef::Alias(inner) => match Check::of(m, inner, labels) {
                    (Some(Check::Whole(lo, hi)), more) => (Some(Check::Whole(lo, hi)), more + 1),
                    (check, more) => (check.map(|c| Check::Inside(Box::new(c))), more + 1),
                },
                _ => tree(),
            },
            _ => tree(),
        }
    }

    /// Asks the local in `slot`.
    pub(super) fn ask_slot(&self, it: &mut Interp<'_>, slot: usize, level: u32) -> Ran<()> {
        if let Check::Whole(lo, hi) = self {
            return is_so((*lo..=*hi).contains(&it.whole(slot)?));
        }
        let v = it.local(slot).clone();
        self.ask(it, &v, level)
    }

    /// Asks `v`, `level` evaluations inside the code that runs.
    pub(super) fn ask(&self, it: &mut Interp<'_>, v: &Value, level: u32) -> Ran<()> {
        match (self, v) {
            (Check::Whole(lo, hi), Value::Int(n)) => is_so(lo <= n && n <= hi),
            (Check::Option(check), Value::Variant(_, _, xs)) => xs.iter().try_for_each(|x| check.ask(it, x, level + 1)),
            (Check::Items(check), Value::List(xs)) => xs.iter().try_for_each(|x| check.ask(it, x, level + 1)),
            (Check::Items(check), Value::Set(xs)) => xs.iter().try_for_each(|x| check.ask(it, x, level + 1)),
            (Check::Entries(keys, values), Value::Map(m)) => {
                if let Some(check) = keys {
                    m.keys().try_for_each(|x| check.ask(it, x, level + 1))?;
                }
                values.iter().try_for_each(|check| m.values().try_for_each(|x| check.ask(it, x, level + 1)))
            }
            (Check::Nested(t), _) => it.aloud(level + 1, |it| it.ends(*t, v)),
            (Check::Parts(checks), Value::Tuple(xs)) => {
                let parts = checks.iter().zip(xs.iter()).filter_map(|(check, x)| Some((check.as_ref()?, x)));
                parts.into_iter().try_for_each(|(check, x)| check.ask(it, x, level + 1))
            }
            (Check::Inside(check), _) => check.ask(it, v, level + 1),
            (Check::Claim(base, claim), _) => {
                base.iter().try_for_each(|check| check.ask(it, v, level + 1))?;
                it.claimed(*claim, v, level + 1)
            }
            (Check::Tree(of), _) => {
                let (ty, labels) = &**of;
                is_so(it.aloud(level, |it| it.conform(v, ty, *labels))?.is_none())
            }
            _ => Err(Stop::Trouble),
        }
    }
}

fn is_so(holds: bool) -> Ran<()> {
    if holds { Ok(()) } else { Err(Stop::Trouble) }
}

impl Interp<'_> {
    /// Whether a claim holds of `v`. One that fails does not.
    fn claimed(&mut self, claim: ClaimId, v: &Value, level: u32) -> Ran<()> {
        let codes = self.codes.clone().ok_or(Stop::Trouble)?;
        let Some(code) = codes.claim(self, claim) else {
            let of = ClaimUse { id: claim, args: Vec::new() };
            return is_so(self.aloud(level, |it| it.claim(v, &of, LabelSet::NONE))?.is_none());
        };
        let at = self.slots.len();
        self.slots.push(v.clone());
        match self.within(&code, at, level) {
            Ok(Value::Bool(true)) => {
                self.slots.truncate(at);
                Ok(())
            }
            _ => Err(Stop::Trouble),
        }
    }
}
