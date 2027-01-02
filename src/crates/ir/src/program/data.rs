//! Types, constants, states and parameters: what a declaration writes about data.

use super::{DeclInfo, LabelSet};
use crate::expr::Expr;
use crate::ids::FnId;
use crate::name::Name;
use crate::ty::{Generic, TraceSet, Ty};
use spec_lang_syntax::Span;

#[derive(Debug)]
pub struct TypeDecl {
    pub info: DeclInfo,
    pub generics: Vec<Generic>,
    pub def: TypeDef,
    /// `@tenant(org)`, on a record.
    pub tenant: Option<Tenant>,
}

/// `@tenant(org, of: orgs_of)`: a value of the record is of whoever its field names, and only they get anything made of it.
#[derive(Clone, Copy, Debug)]
pub struct Tenant {
    /// The index of the field.
    pub field: u32,
    /// `fn orgs_of(by: Id[User]) -> Set[Id[Org]]`: whose rows a caller may have.
    pub of: Option<FnId>,
    pub span: Span,
}

#[derive(Debug)]
pub enum TypeDef {
    /// `type Title = Text where is_title(self);`, `type SeatNo = 1..=200;`.
    Alias(Ty),
    /// `type Task(no: TaskNo, status: Status = Open);`.
    Record(Vec<Field>),
    /// `type Status = Open | Done;`, `type Seat = Free | Held(by: Id[User])`.
    Sum(Vec<Variant>),
    /// `type Change = board.add | board.done;`: a set of rules, for `Trace[Change]`.
    Rules(TraceSet),
}

#[derive(Debug)]
pub struct Field {
    pub name: Name,
    pub ty: Ty,
    /// Evaluated in the type's module when the field is not given.
    pub default: Option<Expr>,
    pub labels: Vec<Label>,
    pub span: Span,
}

#[derive(Debug)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Debug)]
pub struct ConstDecl {
    pub info: DeclInfo,
    pub ty: Option<Ty>,
    pub value: Expr,
}

#[derive(Debug)]
pub struct StateDecl {
    pub info: DeclInfo,
    pub ty: Ty,
    /// `None`: starts empty (a `Map`, `Set`, `List` or `Option`). Of an array, and of a record whose every field has a
    /// default, what it starts as is here though nobody wrote it.
    pub init: Option<Expr>,
    /// `@access(owner -> all, admin -> read)`: what each caller may do with a row. Empty: it is asked about nobody.
    pub access: Vec<RowGrant>,
}

/// A parameter of a `fn`, `rule`, `test` or `law`.
#[derive(Debug)]
pub struct Param {
    pub name: Name,
    pub mode: Mode,
    pub ty: Ty,
    /// Evaluated in the declaring module, with earlier parameters in scope.
    pub default: Option<Expr>,
    pub labels: Vec<Label>,
    /// The labels of its default, which are known once a program is checked: [`Program::labels_of_param`].
    pub by_default: LabelSet,
    pub twice: Option<Twice>,
    pub span: Span,
}

/// What a library says of a parameter of a call to the outside, for whoever makes that call twice (`libs/vocab`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Twice {
    /// `@known_by`: whoever is asked twice under one value does it once. With a name, that value is the entry of a `Map`
    /// whose own name has it in it, in capital or in small letters, and a call without one gets a key from the app.
    KnownBy(Option<String>),
    /// `@only_asks(Get)`: with this variant of its type, by its number there, the call changes nothing.
    OnlyAsks(u32),
}

/// How a parameter takes its argument (card, Machine altitude). The type inside `own T` is [`Param::ty`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Val,
    Own,
    Ref,
    Mut,
}

/// What a value is, wherever it flows (card, Labels).
#[derive(Clone, Debug)]
pub enum Label {
    Pii,
    Secret,
    /// `@access(owner -> read)` on a field.
    Readers(Vec<RowGrant>),
}

/// One clause of a row's access: `owner -> all`.
#[derive(Clone, Debug)]
pub struct RowGrant {
    pub who: Who,
    pub ops: RowOps,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// The row's field that holds the caller, by its index: `row.owner == by`.
    Field(u32),
    Subject(Subject),
}

/// A `fn` that says whether the caller qualifies: `admin(by)`, or `editor(by, row)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    pub f: FnId,
    pub takes_row: bool,
}

/// What a caller may do with a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowOps {
    pub read: bool,
    pub create: bool,
    pub update: bool,
    pub remove: bool,
}
