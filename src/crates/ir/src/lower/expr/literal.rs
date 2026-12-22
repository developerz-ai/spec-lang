//! Number literals. A text literal is `lower/text.rs`.

use crate::error::IrError;
use crate::expr::ExprKind;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::num::{ArithError, Num, Suffix};
use spec_lang_syntax::Span;

impl Lowerer {
    pub(super) fn lower_number(&self, s: &str, span: Span) -> R<ExprKind> {
        match (parse_int(s), Num::parse(s)) {
            (Some(n), _) => Ok(ExprKind::Int(n)),
            (None, Ok(n)) if matches!(n.suffix, Suffix::Time(_)) => match n.whole() {
                Ok(_) => Ok(ExprKind::Num(n)),
                Err(ArithError::Inexact) => {
                    let why = format!("`{s}` is no whole number of nanoseconds, the smallest part of a Time");
                    Err(IrError::error("E-UNIT-ROUND", span, why))
                }
                Err(_) => {
                    Err(IrError::unsupported(span, format!("the time `{s}`: more nanoseconds than 128 bits hold")))
                }
            },
            (None, Ok(n)) if self.core => Ok(ExprKind::Num(n)),
            (None, _) => {
                Err(IrError::unsupported(span, format!("the number `{s}`: only whole numbers and lengths of time")))
            }
        }
    }
}

/// `123`, `1_000`, `0xff`: whole numbers without a unit.
pub(crate) fn parse_int(s: &str) -> Option<i128> {
    let clean: String = s.chars().filter(|c| *c != '_').collect();
    if let Some(hex) = clean.strip_prefix("0x") {
        return i128::from_str_radix(hex, 16).ok();
    }
    if clean.chars().all(|c| c.is_ascii_digit()) { clean.parse().ok() } else { None }
}
