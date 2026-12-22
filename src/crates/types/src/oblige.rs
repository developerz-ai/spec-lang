//! What typing alone cannot decide: that a value is inside a claim, that a contract holds at a call. The checker of
//! proofs decides it, or leaves it to a check when the program runs (`docs/decisions/010-built-in-prover.md`).

use spec_lang_ir::{DeclRef, ExprId, Ty};
use spec_lang_syntax::Span;

/// Something that has to hold at one place of a declaration.
#[derive(Clone, Debug)]
pub struct Obligation {
    pub kind: ObKind,
    pub decl: DeclRef,
    pub at: ExprId,
    pub span: Span,
    pub goal: Goal,
    /// What is known there: the conditions around it.
    pub facts: Vec<Fact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObKind {
    /// A value where a claim is asked for.
    Sub,
    Pre,
    Post,
    Assert,
    /// `m[k]` may have no `k`. Information, never an error.
    MissingKey,
    /// A divisor is not zero.
    Divisor,
    /// A result is inside its word.
    Fits,
    /// Two borrows are of different places.
    Disjoint,
}

#[derive(Clone, Debug)]
pub enum Goal {
    /// Every claim, range and length of `ty` holds of the value.
    Type {
        value: ExprId,
        ty: Ty,
    },
    /// The n-th clause of a contract, with the arguments of `call`.
    Contract {
        callee: DeclRef,
        index: u32,
        call: ExprId,
    },
    Expr(ExprId),
}

/// A condition that was tested on the way, and how it came out.
#[derive(Clone, Copy, Debug)]
pub struct Fact {
    pub expr: ExprId,
    pub holds: bool,
}
