//! How values of each declared type are built: how high the smallest one is, and which types hold themselves.
//! A generator needs both to end; `lower/cycle.rs` refuses a type without a finite value.

use crate::ids::TypeId;
use crate::program::{Field, Program, TypeDef};
use crate::ty::{ClaimUse, Ty, TyArg};
use crate::visit::named_types;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// The height of a value is its number of nested constructors: a number or a text has 0, `[]`, `none` and `Open` 1,
/// `Node(Leaf, right: Leaf)` 2. The height of a type is that of its smallest values.
#[derive(Clone, Debug)]
pub struct Shapes {
    heights: Vec<Option<u32>>,
    /// Per sum, per variant.
    variants: Vec<Vec<Option<u32>>>,
    recursive: Vec<bool>,
    /// A recursive type, or one that can hold a value of one.
    holds: Vec<bool>,
}

impl Shapes {
    pub fn of(p: &Program) -> Shapes {
        let mut s = Shapes {
            heights: vec![None; p.types.len()],
            variants: vec![Vec::new(); p.types.len()],
            recursive: vec![false; p.types.len()],
            holds: vec![false; p.types.len()],
        };
        // The least fixed point: each round knows the types whose smallest value is one constructor higher.
        while s.raise(p) {}
        let parts: Vec<Vec<TypeId>> = p.types.iter().map(|t| parts(&t.def)).collect();
        for (i, t) in p.types.iter().enumerate() {
            let nominal = matches!(t.def, TypeDef::Record(_) | TypeDef::Sum(_));
            s.recursive[i] = nominal && reach(&parts, i)[i];
        }
        for i in 0..p.types.len() {
            s.holds[i] = s.recursive[i] || reach(&parts, i).iter().zip(&s.recursive).any(|(r, rec)| *r && *rec);
        }
        s
    }

    /// The height of the smallest values of `t`; `None`: it has no finite value (`type R(next: R)`).
    pub fn height(&self, t: TypeId) -> Option<u32> {
        self.heights.get(t.index()).copied().flatten()
    }

    /// The height of the smallest values of variant `tag` of the sum `t`.
    pub fn variant(&self, t: TypeId, tag: u32) -> Option<u32> {
        self.variants.get(t.index())?.get(tag as usize).copied().flatten()
    }

    /// Whether `t` is a record or a sum that can hold a value of its own type.
    pub fn is_recursive(&self, t: TypeId) -> bool {
        self.recursive.get(t.index()).copied().unwrap_or(false)
    }

    /// Whether a value of `ty` can hold one of a recursive type.
    pub fn holds_recursive(&self, ty: &Ty) -> bool {
        let mut named = Vec::new();
        named_types(ty, &mut named);
        named.iter().any(|t| self.nests(*t))
    }

    /// The same of a value of `t`: whether nothing says how deep it goes.
    pub fn nests(&self, t: TypeId) -> bool {
        self.holds.get(t.index()).copied().unwrap_or(false)
    }

    /// Whether a round found a smaller value of some type.
    fn raise(&mut self, p: &Program) -> bool {
        let mut changed = false;
        for (i, t) in p.types.iter().enumerate() {
            let height = match &t.def {
                TypeDef::Alias(a) => self.ty(a),
                TypeDef::Record(fields) => self.built(fields),
                TypeDef::Sum(variants) => {
                    self.variants[i] = variants.iter().map(|v| self.built(&v.fields)).collect();
                    self.variants[i].iter().flatten().min().copied()
                }
                TypeDef::Rules(_) => Some(0),
            };
            changed |= height != self.heights[i];
            self.heights[i] = height;
        }
        changed
    }

    /// One constructor around its fields.
    fn built(&self, fields: &[Field]) -> Option<u32> {
        self.around(fields.iter().map(|f| &f.ty))
    }

    fn around<'a>(&self, parts: impl Iterator<Item = &'a Ty>) -> Option<u32> {
        parts.map(|t| self.ty(t)).try_fold(0, |high, h| h.map(|h| high.max(h))).map(|h| h + 1)
    }

    fn ty(&self, t: &Ty) -> Option<u32> {
        match t {
            Ty::Unit
            | Ty::Bool
            | Ty::Int
            | Ty::Text
            | Ty::Bytes
            | Ty::Time
            | Ty::Regex
            | Ty::Url
            | Ty::Date
            | Ty::Token
            | Ty::Data
            | Ty::Float
            | Ty::Word(_)
            | Ty::Decimal(_)
            | Ty::Qty(..)
            | Ty::Id(_)
            | Ty::Range(_)
            | Ty::RangeOf(_)
            | Ty::Func(..)
            | Ty::Trace(_)
            // What stands for it is judged where it is written, as an argument.
            | Ty::Param(_) => Some(0),
            // The empty one.
            Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) => Some(1),
            Ty::Tuple(items) => self.around(items.iter()),
            Ty::Array(item, _) => self.around([&**item].into_iter()),
            Ty::Len(t, ..) | Ty::Where(t, _) | Ty::Replicated(t, _) | Ty::Atomic(t) => self.ty(t),
            // As if every value of an instance held one of each argument.
            Ty::Named(id, args) => {
                args.iter().filter_map(TyArg::ty).try_fold(self.height(*id)?, |high, t| Some(high.max(self.ty(t)?)))
            }
        }
    }
}

impl Program {
    /// Whether a type that nobody knows is in `ty`, or in what that is made of ([`Program::unknown_type`]).
    pub fn holds_unknown(&self, ty: &Ty) -> bool {
        let Some(unknown) = self.unknown_type else { return false };
        let (mut seen, mut todo) = (BTreeSet::new(), Vec::new());
        named_types(ty, &mut todo);
        while let Some(t) = todo.pop() {
            if seen.insert(t) {
                todo.extend(parts(&self.ty(t).def));
            }
        }
        seen.contains(&unknown)
    }
}

/// The declared types a value of this type is made of.
fn parts(def: &TypeDef) -> Vec<TypeId> {
    let mut out = Vec::new();
    match def {
        TypeDef::Alias(a) => named_types(a, &mut out),
        TypeDef::Record(fields) => fields.iter().for_each(|f| named_types(&f.ty, &mut out)),
        TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).for_each(|f| named_types(&f.ty, &mut out)),
        TypeDef::Rules(_) => {}
    }
    out
}

/// Every type `from` is made of, itself only when it holds itself.
fn reach(parts: &[Vec<TypeId>], from: usize) -> Vec<bool> {
    let mut seen = vec![false; parts.len()];
    let mut todo = vec![from];
    while let Some(i) = todo.pop() {
        for t in &parts[i] {
            if !std::mem::replace(&mut seen[t.index()], true) {
                todo.push(t.index());
            }
        }
    }
    seen
}

/// Whether a value of the right shape can still fail to be a `ty`: a range, a size or a claim is left to check. What a
/// record or a sum holds is not looked at: its fields were checked when it was built, and at every write since; what its
/// arguments ask was not, for `Page(xs)` is built as a `Page[Int]` also where a `Page[Score]` is wanted.
pub fn is_refined(p: &Program, ty: &Ty) -> bool {
    match ty {
        Ty::Range(_) | Ty::Len(..) | Ty::Where(..) | Ty::Word(_) | Ty::Array(..) => true,
        Ty::Named(id, args) => match &p.ty(*id).def {
            TypeDef::Alias(a) => is_refined(p, &a.subst(args)),
            TypeDef::Record(_) | TypeDef::Sum(_) => ty.inside().into_iter().any(|t| is_refined(p, t)),
            TypeDef::Rules(_) => false,
        },
        _ => ty.inside().into_iter().any(|t| is_refined(p, t)),
    }
}

/// `ty` without its aliases and claims, and those claims, the innermost first.
pub fn open<'a>(p: &'a Program, ty: impl Into<Cow<'a, Ty>>) -> (Cow<'a, Ty>, Vec<ClaimUse>) {
    let mut claims = Vec::new();
    let mut at = ty.into();
    loop {
        let next = match at {
            Cow::Borrowed(t) => under(p, t, &mut claims),
            Cow::Owned(ref t) => under(p, t, &mut claims).map(|t| Cow::Owned(t.into_owned())),
        };
        match next {
            Some(t) => at = t,
            None => break,
        }
    }
    // What a layout asks of its record is asked of every value of the type.
    let layout = if let Ty::Named(t, _) = &*at { p.layout_of(*t) } else { None };
    claims.extend(layout.and_then(|l| l.claim.clone()));
    claims.reverse();
    (at, claims)
}

/// The type one alias or one claim is around.
fn under<'a>(p: &'a Program, ty: &'a Ty, claims: &mut Vec<ClaimUse>) -> Option<Cow<'a, Ty>> {
    match ty {
        Ty::Where(base, claim) => {
            claims.push(claim.clone());
            Some(Cow::Borrowed(base))
        }
        Ty::Named(id, args) => match &p.ty(*id).def {
            TypeDef::Alias(a) => Some(a.subst(args)),
            TypeDef::Record(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => None,
        },
        _ => None,
    }
}

/// A type inside `t`, borrowed from where `t` is written unless arguments made it.
pub fn within<'a>(t: &Cow<'a, Ty>, part: impl Fn(&Ty) -> Option<&Ty>) -> Option<Cow<'a, Ty>> {
    match t {
        Cow::Borrowed(t) => part(t).map(Cow::Borrowed),
        Cow::Owned(t) => part(t).cloned().map(Cow::Owned),
    }
}
