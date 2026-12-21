//! Number literals. A text literal is `lower/text.rs`.

use crate::error::IrError;
use crate::expr::ExprKind;
use crate::lower::cx::R;
use spec_lang_syntax::Span;

pub(super) fn lower_number(s: &str, span: Span) -> R<ExprKind> {
    Ok(ExprKind::Int(
        parse_int(s).ok_or_else(|| {
            IrError::unsupported(span, format!("the number `{s}`: only whole numbers without a unit"))
        })?,
    ))
}

/// `123`, `1_000`, `0xff`: whole numbers without a unit.
pub(crate) fn parse_int(s: &str) -> Option<i128> {
    let clean: String = s.chars().filter(|c| *c != '_').collect();
    if let Some(hex) = clean.strip_prefix("0x") {
        return i128::from_str_radix(hex, 16).ok();
    }
    if clean.chars().all(|c| c.is_ascii_digit()) { clean.parse().ok() } else { None }
}
