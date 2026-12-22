//! Numbers that are not whole numbers without a suffix, literals with a prefix, and what is called on a type of either
//! (`docs/idea/28-standard-library.md`).

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::num::{Dim, Num, Word};
use spec_lang_ir::{Expr, Lit, OnType};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `0.5`, `10ms`, `1u64`: a value of the type its suffix says.
    pub(super) fn number(&mut self, _n: &Num, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a number that is not whole or has a suffix"))
    }

    /// `(k)[m]`: the number `x` is, with a unit.
    pub(super) fn quantity(&mut self, _env: &mut Env, _x: &Expr, _unit: &Dim, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a unit on a number"))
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
