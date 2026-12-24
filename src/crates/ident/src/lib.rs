//! What a declaration is called and whether it changed.
//!
//! An [`Index`] holds, for every declaration of a program, its identity and
//! four hashes. A hash is over the declaration's own lexemes with their
//! names resolved, never over the IR: a form the language gains hashes
//! without a line here. It covers one declaration; who leans on whom is
//! [`Index::reached`].
//!
//! | Hash | Stays when | Changes when |
//! |---|---|---|
//! | [`DeclEntry::body`] | it is laid out anew, a comment or its `@why` changes, a symbol is written in ASCII, it is renamed or moved, a declaration it names changes | anything it says changes, or a word in it comes to mean another declaration |
//! | [`DeclEntry::runs`] | the same, and its `@cases` change | the same, but for its `@cases` |
//! | [`DeclEntry::iface`] | only its body changes | what a caller is checked against changes (`docs/idea/30-type-rules.md` section 9, Pub) |
//! | [`DeclEntry::text`] | only its layout or a comment changes | anything else does, its `@why` and its name included |
//!
//! What a word means is in [`spec_lang_ir::Program::names`]. A word that is not
//! there counts as written, with everything the module could mean by it beside
//! it. So a missing record hashes too much, never too little.

mod clauses;
mod hash;
mod iface;
mod index;
mod lexed;
mod moves;
mod pieces;
mod scope;

pub use clauses::Clause;
pub use hash::{Handle, HandleError, Hash, Prefix, Space};
pub use index::{DeclEntry, Index};
pub use moves::Moves;
