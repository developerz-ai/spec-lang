//! What a declaration is called and whether it changed.
//!
//! An [`Index`] holds, for every declaration of a program, its identity and
//! three hashes. A hash is over the declaration's own lexemes with their
//! names resolved, never over the IR: a form the language gains hashes
//! without a line here. It covers one declaration; who leans on whom is
//! [`Index::closure`].
//!
//! | Hash | Stays when | Changes when |
//! |---|---|---|
//! | [`DeclEntry::body`] | it is laid out anew, a comment or its `@why` changes, a symbol is written in ASCII, it is renamed or moved, a declaration it names changes | anything it says changes, or a word in it comes to mean another declaration |
//! | [`DeclEntry::iface`] | only its body changes | what a caller is checked against changes (`docs/idea/30-type-rules.md` section 9, Pub) |
//! | [`DeclEntry::text`] | only its layout or a comment changes | anything else does, its `@why` and its name included |
//!
//! A word whose meaning the program does not record ([`names`]) counts as
//! written, with everything the module could mean by it beside it. So a
//! missing record hashes too much, never too little.

mod hash;
mod iface;
mod index;
mod lexed;
mod library;
mod moves;
pub mod names;
mod pieces;
mod scope;

pub use hash::{Handle, HandleError, Hash, Prefix, Space};
pub use index::{DeclEntry, Index};
pub use moves::Moves;
