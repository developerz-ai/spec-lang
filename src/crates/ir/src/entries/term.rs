//! What a key is, as far as the text of a rule tells it.

use crate::expr::{BinOp, Callee, CmpOp, Lit, UnOp};
use crate::ids::{ConstId, StateId, TypeId};
use crate::name::Name;
use crate::num::{Dim, Num};
use crate::program::{Program, TypeDef};

/// A value made of what a call is given and of the world before it. The same term is the same value; two terms may be
/// one value too, and nobody looks into that: a key is written one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Param(Name),
    Const(ConstId),
    /// What the state held before the rule.
    State(StateId),
    /// `Id.fresh()`: an id no entry has. Which one makes no difference.
    Fresh,
    Unit,
    Bool(bool),
    Int(i128),
    Num(Num),
    Text(String),
    Lit(Lit),
    /// A variant without fields.
    Variant(TypeId, u32),
    /// An argument left to its default.
    Omitted,
    Made(Head, Vec<Term>),
}

/// How a [`Term`] is made of others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Call(Callee),
    /// A member of a value, and the names its arguments were given by.
    Member(Name, Vec<Option<String>>),
    Field(Name),
    Index,
    With(Vec<Name>),
    Unary(UnOp),
    Binary(BinOp),
    Compare(Vec<CmpOp>),
    Quant(Dim),
    /// The texts between the parts.
    Interp(Vec<String>),
    Else,
    Tuple,
    List,
    Set,
}

impl Term {
    /// `args` put together. A field of a record that was just made is what it was made with.
    pub(super) fn made(p: &Program, head: Head, mut args: Vec<Term>) -> Term {
        if let (Head::Field(name), [Term::Made(Head::Call(Callee::Record(t)), given)]) = (&head, &mut args[..])
            && let TypeDef::Record(fields) = &p.ty(*t).def
            && let Some(i) = fields.iter().position(|f| &f.name == name)
            && given.get(i).is_some_and(|x| *x != Term::Omitted)
        {
            return given.swap_remove(i);
        }
        Term::Made(head, args)
    }

    pub(super) fn any(&self, of: &dyn Fn(&Term) -> bool) -> bool {
        of(self) || matches!(self, Term::Made(_, args) if args.iter().any(|x| x.any(of)))
    }

    /// Whether a note is asked to name it: what a call is given, a constant, a state, a new id, a part of one, or a
    /// record of them. What is worked out from them may be named, and need not be.
    pub fn is_plain(&self) -> bool {
        match self {
            Term::Made(Head::Call(Callee::Record(_) | Callee::Variant(..)) | Head::Field(_) | Head::Tuple, args) => {
                args.iter().all(Term::is_plain)
            }
            Term::Made(..) => false,
            _ => true,
        }
    }
}
