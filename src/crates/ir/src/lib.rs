//! The resolved program: what the interpreter runs and what every emitter prints.
//!
//! [`load_project`] reads a directory of `.slg` files (the path is the module:
//! `todo/model.slg` is `todo.model`), parses each with `spec-lang-syntax`, and
//! lowers the syntax trees into one [`Program`]:
//!
//! * every name is resolved: a bare name in an expression is a local, a
//!   declaration of this module, a name bound by `use`, or a core name, and the
//!   IR says which ([`expr::ExprKind`]); imports are flattened away;
//! * declarations are split by kind into typed tables ([`TypeDecl`], [`StateDecl`],
//!   [`FnDecl`], [`RuleDecl`], [`TestDecl`], [`LawDecl`], [`AppDecl`], ...),
//!   addressed by ids ([`ids`]);
//! * what each word of the text was resolved to is kept beside the IR ([`names`]);
//! * notes are interpreted: `@guard` clauses become an ordered list of
//!   [`Guard`]s, `@cases` a list of [`Case`]s, `@given` a list of [`Given`]s,
//!   `@target` and the notes of a library fields of [`AppDecl`];
//! * `use <name>;` that names no module loads the library `libs/<name>/`
//!   ([`library`]): its notes, triggers, handlers and app shape are data the
//!   lowering checks against, as are those a module declares; the toolchain knows no library by name;
//! * parameter, field and state types are [`Ty`]s, with claims (`T where p`)
//!   kept as expressions over `self`.
//!
//! What it does not do: infer or check the types of expressions. The IR
//! knows declared types; an expression's type is found by running it.
//! Anything outside the supported subset is an [`IrError`] with code
//! `unsupported`, never a silent drop.

pub mod core;
mod date;
pub mod entries;
pub mod error;
mod expand;
pub mod expr;
mod form;
pub mod ids;
pub mod laws;
mod libfiles;
pub mod library;
mod load;
mod lower;
mod mentions;
pub mod name;
pub mod names;
mod native;
pub mod num;
mod number;
pub mod one_answer;
mod patterns;
pub mod program;
mod records;
pub mod refs;
pub mod shape;
mod stands;
pub mod ty;
pub mod url;
pub mod visit;

pub use core::{Core, CoreHead, CoreIds, CoreSig, CoreTable};
pub use date::Date;
pub use error::IrError;
pub use expand::CORE_KINDS;
pub use expr::*;
pub use ids::*;
pub use library::*;
pub use load::{
    LoadFailure, Rest, Texts, is_source, load_file, load_project, load_project_with, load_sources, load_sources_with,
    load_texts, not_read, read_project, source_dirs,
};
pub use lower::text::{escape, note_text, quote, quote_bytes};
pub use lower::{core_notes, nearest, slots_of, variant_written};
pub use mentions::{Mentions, mentions};
pub use name::Name;
pub use names::{NameTarget, NameUse};
pub use native::{CheckOp, EngineOp, ExpandOp, Native};
pub use number::{Change, change};
pub use patterns::{Patterned, Regex};
pub use program::*;
pub use shape::{Shapes, is_refined, open, within};
pub use stands::{Hop, Reach, Stand};
pub use ty::*;
pub use url::Address;
