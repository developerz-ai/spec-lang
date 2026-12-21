//! Types, constants, states and parameters: what a declaration writes about data.

use super::DeclInfo;
use crate::expr::Expr;
use crate::ids::RuleId;
use crate::ty::Ty;
use spec_lang_syntax::Span;

#[derive(Debug)]
pub struct TypeDecl {
    pub info: DeclInfo,
    pub def: TypeDef,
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
    Rules(Vec<RuleId>),
}

#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    /// Evaluated in the type's module when the field is not given.
    pub default: Option<Expr>,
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
    /// `None`: starts empty (a `Map`, `Set`, `List` or `Option`).
    pub init: Option<Expr>,
}

/// A parameter of a `fn`, `rule`, `test` or `law`.
#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
    /// Evaluated in the declaring module, with earlier parameters in scope.
    pub default: Option<Expr>,
    pub span: Span,
}
