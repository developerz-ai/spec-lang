//! Kinds a library or a module declares, and what each use of a word became (`docs/idea/09-extending.md`).

use super::{DeclInfo, NoteUse};
use crate::ids::{DeclRef, ModuleId};
use crate::ty::Ty;
use spec_lang_syntax::{Span, ast};

/// `kind query[T](..) -> T { ... }`.
#[derive(Debug)]
pub struct KindSig {
    pub info: DeclInfo,
    /// A use has `( )`.
    pub data: bool,
    pub body: BodyRule,
}

/// What a use may write after `=`.
#[derive(Clone, Debug)]
pub enum BodyRule {
    None,
    /// `-> Text`.
    Of(Ty),
    /// `kind query[T](..) -> T`: a type of the use's own.
    Own,
}

/// One use of a kind, or of a note with a template.
#[derive(Debug)]
pub struct Expansion {
    /// The library of the word; for a program's own, its module.
    pub library: String,
    pub word: String,
    pub is_note: bool,
    /// Where it is used.
    pub module: ModuleId,
    /// What the use declares: `Taken`.
    pub name: String,
    pub site: Span,
    pub name_span: Span,
    /// Each role and its declaration, in template order.
    pub parts: Vec<(String, DeclRef)>,
    /// The notes the kind reads.
    pub notes: Vec<NoteUse>,
    /// The declarations it stands for, as `view --as expanded` prints them.
    pub decls: Vec<ast::Decl>,
}
