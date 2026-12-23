//! What the words of a source text mean, word by word: what name resolution
//! knows and a reader of the text does not.

use crate::expr::Effect;
use crate::ids::{DeclRef, ModuleId, TypeId};
use spec_lang_syntax::Span;

/// One word, and what it was resolved to. The word that declares or binds a name means what it names.
///
/// No entry stands for what is no name of the program: a word of the core library, a field, an error, the name of
/// an argument, what a note's own type offers. Nor does the loader give one to a state read from a world of a
/// trace, `w.tasks`, which only a type tells from a field ([`crate::refs::world_reads`]): `spec-lang-verbs` adds
/// those of a project, from the typed lowering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameUse {
    /// The word; for a module in a `use`, its whole path.
    pub span: Span,
    pub to: NameTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameTarget {
    /// A declaration, or a word of a library: a handler, a note, a trigger.
    Decl(DeclRef),
    /// A variant of a type, by its tag.
    Variant(TypeId, u32),
    Module(ModuleId),
    /// A local, by the span of the word that binds it. No word binds `it` and `self`: theirs is the span of the
    /// argument and of the claim they stand in.
    Local(Span),
    /// An operation of a handler: the `line` of `out.line`.
    Op(Effect),
}
