//! Numbers that are not whole numbers without a suffix, literals with a prefix, and what is called on a type of either
//! (`docs/idea/28-standard-library.md`).

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::num::{Dim, Num, Word};
use spec_lang_ir::{BinOp, Expr, Lit, OnType, UnOp};
use spec_lang_syntax::Span;
use std::cmp::Ordering;

impl Interp<'_> {
    /// `0.5`, `10ms`, `1u64`: a value of the type its suffix says.
    pub(super) fn number(&mut self, _n: &Num, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a number that is not whole or has a suffix"))
    }

    /// `(k)[m]`: the number `x` is, with a unit.
    pub(super) fn quantity(&mut self, _env: &mut Env, _x: &Expr, _unit: &Dim, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a unit on a number"))
    }

    /// `-x`, `+x`.
    pub(super) fn signed(&mut self, _op: UnOp, _x: Value, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "the sign of a number that is no Int"))
    }

    /// `a op b`, where one of them at least is no `Int`.
    pub(super) fn measures(&mut self, _op: BinOp, _a: Value, _b: Value, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "arithmetic on numbers that are no Int"))
    }

    /// How `a` stands to `b`, where one of them at least is no `Int`.
    pub(super) fn order(&mut self, _a: &Value, _b: &Value, span: Span) -> Halted<Ordering> {
        Err(Halt::unsupported(span, "`<` on numbers that are no Int"))
    }

    /// `lo..=hi` over numbers that are no `Int`.
    pub(super) fn range(&mut self, _lo: Value, _hi: Value, _inclusive: bool, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a range over numbers that are no Int"))
    }

    pub(super) fn literal(&mut self, _l: &Lit, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a literal with a prefix"))
    }

    /// `x ± by`: from `x - by` to `x + by`, both included.
    pub(super) fn around(&mut self, _env: &mut Env, _x: &Expr, _by: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`±`"))
    }

    /// `u8(n)`: `n` fits, or the claim is broken.
    pub(super) fn word(&mut self, _w: Word, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a conversion to a machine word"))
    }

    /// `u8.wrap(n)`, `u32.of_bytes(b, e)`.
    pub(super) fn on_type(&mut self, _w: Word, _op: OnType, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a member called on a type"))
    }

    /// `Array(fill: x)`: `x` as often as the type says.
    pub(super) fn array_fill(&mut self, _env: &mut Env, _x: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`Array(fill: ..)`"))
    }
}
