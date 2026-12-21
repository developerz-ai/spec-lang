//! What the words of a source text mean, word by word: what name resolution
//! knows and a reader of the text does not.

use spec_lang_ir::{DeclRef, HandlerId, ModuleId, TypeId};
use spec_lang_syntax::Span;

/// One word, and what it was resolved to. A table of them is sorted by file, then by offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameUse {
    pub span: Span,
    pub to: NameTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameTarget {
    Decl(DeclRef),
    /// A variant of a type, by its tag.
    Variant(TypeId, u32),
    Module(ModuleId),
    /// A local, by the span of the word that binds it. That word names itself.
    Local(Span),
    Handler(HandlerId),
    /// A note or a trigger of a library.
    Note {
        library: String,
    },
}
