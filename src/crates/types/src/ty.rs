//! The type of an expression. A declared type ([`spec_lang_ir::Ty`]) keeps its claims; this one has none, so two are
//! equal when a value of one can stand for the other (`docs/idea/03-types-and-claims.md`).

use spec_lang_ir::num::{Dim, Word};
use spec_lang_ir::{Brand, ModuleId, RuleId, Scale, Size, TypeId};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Type {
    Unit,
    Bool,
    Text,
    Bytes,
    Time,
    Regex,
    Url,
    Date,
    Token,
    Data,
    /// A whole number, and its unit or currency.
    Int(Dim),
    Word(Word),
    Decimal(Scale, Dim),
    Float(Dim),
    /// The n-th generic parameter of the declaration.
    Param(u32),
    Named(TypeId, Vec<TypeArg>),
    Id(Brand),
    Option(Box<Type>),
    List(Box<Type>),
    Set(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    /// `all(a: .., b: ..)`: a tuple whose parts have names.
    Group(Vec<(String, Type)>),
    RangeOf(Box<Type>),
    Func(Vec<Type>, Box<Type>),
    Atomic(Box<Type>),
    Array(Box<Type>, Size),
    /// `try_call(x)`, and the reply of a step.
    Result(Box<Type>),
    /// What a `try_call` caught.
    Failure,
    /// An event of a trace over these rules, those they cause included; so are the next three.
    Event(Vec<RuleId>),
    Reply(Vec<RuleId>),
    Step(Vec<RuleId>),
    Trace(Vec<RuleId>),
    /// The value of every state, read from this module.
    World(ModuleId),
    /// `fail` and `return`: no value.
    Never,
    /// Not known yet. Only while a declaration is typed.
    Var(u32),
    /// Already reported: equal to everything.
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeArg {
    Ty(Type),
    Dim(Dim),
    Size(Size),
}
