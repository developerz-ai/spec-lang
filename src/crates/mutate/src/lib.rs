//! Small changes of a program, each a mistake somebody could make. A check that notices one says something about the
//! place; a change that no check notices is a question nobody has answered.
//!
//! | Of | Gives | A check should |
//! |---|---|---|
//! | [`changes`] | a `fn`, a `rule`, a `flow` or the `@access` of a `state` with one thing in it another | fail |
//! | [`repairs`] | those of them that could mend a mistake | turn green |
//! | [`denials`] | a test, a law or a claim that asks for the opposite | fail: else it never came to that place |
//! | [`constants`] | a body with a constant in the place of one expression | turn green where the mistake is |
//! | [`specials`] | a branch on a value of an example, without the branch | be another than that example's |
//!
//! A mutant is a piece of text in place of another, so it can be shown, loaded like any edit, and applied. Nothing is
//! run here. Whether a mutant is a program at all, loading it says.

mod changes;
mod denials;
mod pieces;
mod specials;
mod walk;

pub use changes::{changes, repairs};
pub use denials::{denials, wanted};
pub use pieces::constants;
pub use specials::{Special, literals, specials};

use spec_lang_ir::{DeclRef, Program};
use spec_lang_syntax::Span;

/// What kind of mistake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    /// `<` for `<=`: the edge itself falls on the other side.
    Edge,
    /// The opposite of a comparison or a condition.
    Negate,
    /// `or` for `and`, or one side alone.
    Logic,
    /// Another number, by one.
    Number,
    /// `-` for `+`, `+` for `*`.
    Arithmetic,
    /// `..<` for `..=`.
    Range,
    /// `true` for `false`.
    Bool,
    /// An empty text for a text.
    Text,
    /// Another variant of the type.
    Variant,
    /// `any` for `all`, `max` for `min`, `last` for `first`.
    Method,
    /// Two arguments in each other's place.
    Arguments,
    /// Another function that takes and gives the same.
    Function,
    /// A clause of `@guard` or `@access`, or the `by:` of an `@edge`, that lets everybody pass.
    GuardGone,
    /// Two of its clauses in the other order: another refusal when both refuse.
    GuardOrder,
    /// A clause of `@guard` that is not there yet. Only a mend: whoever left it out made no mistake that can be made
    /// again.
    GuardNew,
    /// A statement that is not there.
    StatementGone,
    /// An `@edge` that is not there: a move less that is legal.
    EdgeGone,
    /// What somebody may do with the rows of a state: more, or less.
    Grant,
    /// The opposite of what a check asks for.
    Denial,
    /// A constant for whatever an expression gives.
    Constant,
}

impl Op {
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Edge => "edge",
            Op::Negate => "negate",
            Op::Logic => "logic",
            Op::Number => "number",
            Op::Arithmetic => "arithmetic",
            Op::Range => "range",
            Op::Bool => "bool",
            Op::Text => "text",
            Op::Variant => "variant",
            Op::Method => "method",
            Op::Arguments => "arguments",
            Op::Function => "function",
            Op::GuardGone => "guard gone",
            Op::GuardOrder => "guard order",
            Op::GuardNew => "guard new",
            Op::StatementGone => "statement gone",
            Op::EdgeGone => "edge gone",
            Op::Grant => "grant",
            Op::Denial => "denial",
            Op::Constant => "constant",
        }
    }
}

/// A program but for one piece of its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mutant {
    pub op: Op,
    /// The declaration it changes.
    pub decl: DeclRef,
    pub span: Span,
    /// What stands there instead.
    pub text: String,
}

impl Mutant {
    /// What stands there in the program.
    pub fn was<'p>(&self, p: &'p Program) -> &'p str {
        p.snippet(self.span)
    }

    /// What it does, for whoever is offered it: `` `>=` for `>` in ledger.transfer ``.
    pub fn does(&self, p: &Program) -> String {
        let decl = p.qualified(p.info(self.decl));
        match self.op {
            Op::GuardNew => format!("`{}`, a new clause of {decl}", self.text.trim()),
            _ => format!("`{}` for `{}` in {decl}", self.text, self.was(p)),
        }
    }

    /// The text of the file it changes, with the change.
    pub fn apply(&self, file: &str) -> Option<String> {
        let (before, after) = (file.get(..self.span.lo as usize)?, file.get(self.span.hi as usize..)?);
        Some([before, &self.text, after].concat())
    }
}
