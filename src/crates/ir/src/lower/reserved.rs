//! What a later 1.x may give a meaning (decision 020). A program neither uses it nor gives its name to something of its
//! own: with the version that adds one it would mean another thing.

use crate::error::IrError;
use spec_lang_syntax::Span;
use std::fmt::Display;

/// The type of the design whose copies stand in several places.
pub(crate) const REPLICATED: &str = "Replicated";

/// `form` is no part of 1.0; `now` says what to write.
pub(crate) fn reserved(at: Span, form: impl Display, now: &str) -> IrError {
    IrError::error("E-RESERVED", at, format!("{form} is not part of 1.0")).with_note(now)
}
