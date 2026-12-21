//! How values of each declared type are built: how high the smallest one is, and which types hold themselves.
//! A generator needs both to end; `lower/cycle.rs` refuses a type without a finite value.

use crate::ids::TypeId;
use crate::program::{Field, Program, TypeDef};
use crate::ty::{Claim, Ty};
use crate::visit::named_types;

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
        named.iter().any(|t| self.holds.get(t.index()).copied().unwrap_or(false))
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
            Ty::Unit | Ty::Bool | Ty::Int | Ty::Text | Ty::Range { .. } | Ty::Trace(_) => Some(0),
            // The empty one.
            Ty::Option(_) | Ty::List(_) | Ty::Set(_) | Ty::Map(..) => Some(1),
            Ty::Tuple(items) => self.around(items.iter()),
            Ty::Where(base, _) => self.ty(base),
            Ty::Named(id) => self.height(*id),
        }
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

/// Whether a value of the right shape can still fail to be a `ty`: a range or a claim is left to check. What a record
/// or a sum holds is not looked at: its fields were checked when it was built, and at every write since.
pub fn is_refined(p: &Program, ty: &Ty) -> bool {
    match ty {
        Ty::Range { .. } | Ty::Where(..) => true,
        Ty::Option(t) | Ty::List(t) | Ty::Set(t) => is_refined(p, t),
        Ty::Map(k, v) => is_refined(p, k) || is_refined(p, v),
        Ty::Tuple(ts) => ts.iter().any(|t| is_refined(p, t)),
        Ty::Named(id) => matches!(&p.ty(*id).def, TypeDef::Alias(a) if is_refined(p, a)),
        Ty::Unit | Ty::Bool | Ty::Int | Ty::Text | Ty::Trace(_) => false,
    }
}

/// `ty` without its aliases and claims, and those claims, the innermost first.
pub fn open<'a>(p: &'a Program, ty: &'a Ty) -> (&'a Ty, Vec<&'a Claim>) {
    match ty {
        Ty::Where(base, claim) => {
            let (inner, mut claims) = open(p, base);
            claims.push(claim);
            (inner, claims)
        }
        Ty::Named(id) => match &p.ty(*id).def {
            TypeDef::Alias(a) => open(p, a),
            _ => (ty, Vec::new()),
        },
        _ => (ty, Vec::new()),
    }
}
