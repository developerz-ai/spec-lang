//! The context of one body being lowered: whose it is, what it may do, and its locals.

use crate::error::IrError;
use crate::expr::PlaceRoot;
use crate::ids::ModuleId;
use crate::name::Name;
use crate::ty::Ty;
use spec_lang_syntax::Span;

pub(crate) type R<T> = Result<T, IrError>;

/// What kind of body is being lowered: decides what it may write and call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyKind {
    Fn,
    Rule,
    Task,
    Test,
    Law,
    /// A `where` claim on `self`.
    Claim,
    /// A constant, default, state initial value, `@given` or `@cases` value.
    Value,
}

#[derive(Debug)]
pub(super) struct Local {
    pub(super) name: String,
    pub(super) mutable: bool,
    /// The type written on it (`var x: T`).
    pub(super) ty: Option<Ty>,
    /// The word that binds it; for `it` and `self`, which no word binds, the argument or claim they stand in.
    pub(super) bound: Span,
}

/// The lowering context of one body.
#[derive(Debug)]
pub(crate) struct Cx {
    pub(crate) module: ModuleId,
    pub(crate) body: BodyKind,
    pub(super) locals: Vec<Local>,
}

impl Cx {
    pub(crate) fn new(module: ModuleId, body: BodyKind) -> Self {
        Cx { module, body, locals: Vec::new() }
    }

    pub(crate) fn mark(&self) -> usize {
        self.locals.len()
    }

    pub(crate) fn pop_to(&mut self, mark: usize) {
        self.locals.truncate(mark);
    }

    /// `it` of an argument, or `self` of a claim.
    pub(super) fn push_implicit(&mut self, name: &str, stands_in: Span) {
        self.locals.push(Local { name: name.to_string(), mutable: false, ty: None, bound: stands_in });
    }

    /// The local that `name`, the word at `word`, means: one of the same file, since a kind's template and a use of it
    /// do not see each other's.
    pub(super) fn local(&self, name: &str, word: Span) -> Option<&Local> {
        self.locals.iter().rev().find(|l| l.name == name && l.bound.file == word.file)
    }

    pub(crate) fn is_local(&self, name: &str, word: Span) -> bool {
        self.local(name, word).is_some()
    }

    /// Write a type on the innermost local.
    pub(crate) fn type_last(&mut self, ty: &Ty) {
        if let Some(l) = self.locals.last_mut() {
            l.ty = Some(ty.clone());
        }
    }

    /// The place a changeable local names; `None` for a `let`, a parameter or a loop variable.
    pub(crate) fn place_root(&self, name: &str, word: Span) -> Option<PlaceRoot> {
        let l = self.local(name, word).filter(|l| l.mutable)?;
        Some(PlaceRoot::Local { name: Name::new(&l.name), ty: l.ty.clone() })
    }
}
