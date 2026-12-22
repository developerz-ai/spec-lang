//! Identities and tokens made of a number or a text, in tests and constants (`docs/idea/28-standard-library.md`).

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `Id(1)`.
    pub(crate) fn id_of(&mut self, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`Id(..)`"))
    }

    /// `Token("t1")`.
    pub(crate) fn token_of(&mut self, _args: Vec<Option<Value>>, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`Token(..)`"))
    }
}
