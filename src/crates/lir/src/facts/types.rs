//! Facts of declared types: which checks can say no, and which fields a target must hold behind a pointer.

use crate::program::{Field, Lir, TypeDef};
use crate::ty::{DTy, LTy};
use spec_lang_ir::TypeId;
use std::collections::BTreeSet;

/// The field lists of a type: one for a record, one per variant for a sum, none for the rest and for built-in types.
pub(super) fn shapes(lir: &Lir, id: TypeId) -> Vec<&[Field]> {
    let d = lir.ty(id);
    match &d.def {
        _ if d.builtin => Vec::new(),
        TypeDef::Record { fields } => vec![fields.as_slice()],
        TypeDef::Sum { variants } => variants.iter().map(|v| v.fields.as_slice()).collect(),
        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
    }
}

/// Per type: whether every value of its `LTy` conforms to it.
pub(super) fn trivial(lir: &Lir) -> Vec<bool> {
    let mut out = vec![true; lir.types.len()];
    loop {
        let mut changed = false;
        for i in 0..lir.types.len() {
            let ok = match &lir.types[i].def {
                TypeDef::Alias { of } => is_trivial(&out, of),
                // The typing makes the two rule sets of an event and its declared type equal.
                TypeDef::RuleSet { .. } | TypeDef::Template => true,
                TypeDef::Record { .. } | TypeDef::Sum { .. } => {
                    let id = TypeId(u32::try_from(i).unwrap_or(u32::MAX));
                    shapes(lir, id).into_iter().flatten().all(|f| is_trivial(&out, &f.check))
                }
            };
            changed |= out[i] && !ok;
            out[i] &= ok;
        }
        if !changed {
            return out;
        }
    }
}

pub(super) fn is_trivial(types: &[bool], d: &DTy) -> bool {
    match d {
        DTy::Unit
        | DTy::Bool
        | DTy::Int
        | DTy::Text
        | DTy::Time
        | DTy::Decimal { .. }
        | DTy::Exact
        | DTy::Id(_)
        | DTy::Date
        | DTy::Url
        | DTy::Token
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Func(..)
        | DTy::Trace(_)
        | DTy::Unchecked(_) => true,
        DTy::Range { .. }
        | DTy::Where(..)
        | DTy::Word(_)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Len { .. } => false,
        DTy::Named(t) => types[t.index()],
        // A program keeps a word inside its own range, whichever way it changes.
        DTy::Atomic(_) => true,
        DTy::Option(t) | DTy::List(t) | DTy::Array(t, _) | DTy::Set(t) | DTy::Qty(t, _) => is_trivial(types, t),
        DTy::Map(k, v) => is_trivial(types, k) && is_trivial(types, v),
        DTy::Tuple(ts) => ts.iter().all(|t| is_trivial(types, t)),
    }
}

/// The types a value of `t` holds in place: not through a List, a Set or a Map, which hold theirs apart.
fn in_place(t: &LTy, out: &mut BTreeSet<TypeId>) {
    match t {
        LTy::Named(id) => {
            out.insert(*id);
        }
        LTy::Option(x) | LTy::Outcome(x) | LTy::Array(x, _) | LTy::Atomic(x) => in_place(x, out),
        LTy::Tuple(xs) => xs.iter().for_each(|x| in_place(x, out)),
        LTy::Unit
        | LTy::Bool
        | LTy::Int
        | LTy::Text
        | LTy::Time
        | LTy::Decimal { .. }
        | LTy::Exact
        | LTy::Word(_)
        | LTy::Id(_)
        | LTy::Date
        | LTy::Url
        | LTy::Token
        | LTy::Regex
        | LTy::Float
        | LTy::Bytes
        | LTy::Data
        | LTy::Qty(..)
        | LTy::List(_)
        | LTy::Set(_)
        | LTy::Map(..)
        | LTy::Range(_)
        | LTy::Func(..)
        | LTy::Event(_)
        | LTy::Reply(_)
        | LTy::Failure
        | LTy::Step(_)
        | LTy::World
        | LTy::Trace(_)
        | LTy::Never => {}
    }
}

/// `(type, variant or 0, field)` of every field through which a type holds itself in place.
pub(super) fn boxed(lir: &Lir) -> BTreeSet<(TypeId, u32, u32)> {
    let id = |i: usize| TypeId(u32::try_from(i).unwrap_or(u32::MAX));
    // Per type, what its fields hold, closed over fields of fields.
    let mut holds: Vec<BTreeSet<TypeId>> = (0..lir.types.len())
        .map(|i| {
            let mut out = BTreeSet::new();
            shapes(lir, id(i)).into_iter().flatten().for_each(|f| in_place(&f.ty, &mut out));
            out
        })
        .collect();
    loop {
        let mut changed = false;
        for i in 0..holds.len() {
            let more: BTreeSet<TypeId> = holds[i].iter().flat_map(|t| holds[t.index()].iter().copied()).collect();
            let before = holds[i].len();
            holds[i].extend(more);
            changed |= holds[i].len() != before;
        }
        if !changed {
            break;
        }
    }
    let mut out = BTreeSet::new();
    // The values of a view are held as those of what it is of.
    for (i, of) in (0..lir.types.len()).map(|i| (i, lir.values_of(id(i)))) {
        for (tag, fields) in (0..).zip(shapes(lir, id(i))) {
            for (index, f) in (0..).zip(fields) {
                let mut direct = BTreeSet::new();
                in_place(&f.ty, &mut direct);
                if direct.iter().any(|t| *t == of || holds[t.index()].contains(&of)) {
                    out.insert((id(i), tag, index));
                }
            }
        }
    }
    out
}
