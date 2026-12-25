//! Rows that not every caller may see or change: `@access(owner -> all)` on a state (`docs/idea/27-authorization.md`).

use super::*;
use crate::refs::{Phase, RefKind, Target, refs_of};
use crate::shape::open;
use crate::ty::Ty;

/// What a rule does with a row of a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowOp {
    Create,
    Update,
    Remove,
}

impl RowOp {
    pub fn as_str(self) -> &'static str {
        match self {
            RowOp::Create => "create",
            RowOp::Update => "update",
            RowOp::Remove => "remove",
        }
    }
}

impl RowOps {
    pub const READ: RowOps = RowOps { read: true, create: false, update: false, remove: false };
    pub const WRITE: RowOps = RowOps { read: false, create: true, update: true, remove: true };
    pub const ALL: RowOps = RowOps { read: true, ..RowOps::WRITE };

    /// What a word on the right of `who -> what` allows.
    pub fn named(word: &str) -> Option<RowOps> {
        const NONE: RowOps = RowOps { read: false, create: false, update: false, remove: false };
        Some(match word {
            "read" => RowOps::READ,
            "create" => RowOps { create: true, ..NONE },
            "update" => RowOps { update: true, ..NONE },
            "remove" => RowOps { remove: true, ..NONE },
            "write" => RowOps::WRITE,
            "all" => RowOps::ALL,
            _ => return None,
        })
    }

    pub fn and(self, other: RowOps) -> RowOps {
        RowOps {
            read: self.read || other.read,
            create: self.create || other.create,
            update: self.update || other.update,
            remove: self.remove || other.remove,
        }
    }

    pub fn allows(self, op: RowOp) -> bool {
        match op {
            RowOp::Create => self.create,
            RowOp::Update => self.update,
            RowOp::Remove => self.remove,
        }
    }
}

impl Program {
    /// The record that the rows of `ty` are, with its type arguments: `ty` is a `Map` to one.
    pub fn row_of(&self, ty: &Ty) -> Option<Ty> {
        let (ty, _) = open(self, ty);
        let Ty::Map(_, row) = &*ty else { return None };
        let (row, _) = open(self, &**row);
        let is_record = matches!(&*row, Ty::Named(t, _) if matches!(self.ty(*t).def, TypeDef::Record(_)));
        is_record.then(|| row.into_owned())
    }

    /// The type of the field number `i` of the record `row`.
    pub fn field_of_row(&self, row: &Ty, i: u32) -> Option<Ty> {
        let Ty::Named(t, args) = row else { return None };
        let TypeDef::Record(fields) = &self.ty(*t).def else { return None };
        Some(fields.get(i as usize)?.ty.subst(args).into_owned())
    }

    /// The states whose rows the caller of `d` is asked about: of a rule or a task those it writes, of a `fn` those it
    /// reads; by itself, or through what it calls that names no caller. Not those that its `@access` reads: that one is
    /// asked of all the rows, before it is known which of them the caller sees.
    pub fn rows_asked(&self, d: DeclRef) -> BTreeSet<StateId> {
        let kind = if matches!(d, DeclRef::Fn(_)) { RefKind::Reads } else { RefKind::Writes };
        let (mut seen, mut todo, mut out) = (BTreeSet::from([d]), vec![d], BTreeSet::new());
        while let Some(at) = todo.pop() {
            for r in refs_of(self, at).into_iter().filter(|r| !matches!(r.phase, Phase::Access | Phase::Cases)) {
                match r.to {
                    Target::Decl(DeclRef::State(s)) if r.kind == kind && !self.state(s).access.is_empty() => {
                        out.insert(s);
                    }
                    Target::Decl(to) if r.kind == RefKind::Calls && self.goes_on(kind, to) && seen.insert(to) => {
                        todo.push(to);
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// Whether what `to` does is done for the caller of whoever calls it.
    fn goes_on(&self, kind: RefKind, to: DeclRef) -> bool {
        match to {
            DeclRef::Fn(f) => kind == RefKind::Reads && self.func(f).access.is_empty(),
            DeclRef::Rule(r) => !self.rule(r).params.iter().any(|x| x.name == "by"),
            _ => false,
        }
    }
}
