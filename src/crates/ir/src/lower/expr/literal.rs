//! Number literals. A text literal is `lower/text.rs`.

use crate::error::IrError;
use crate::expr::ExprKind;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::num::{ArithError, Num, NumError, Suffix, UnitLit, unit_expr};
use spec_lang_syntax::{Span, ast};

impl Lowerer {
    pub(in crate::lower) fn lower_number(&self, s: &str, span: Span) -> R<ExprKind> {
        match (parse_int(s), Num::parse(s)) {
            (Some(n), _) => Ok(ExprKind::Int(n)),
            (None, Ok(n)) if matches!(n.suffix, Suffix::Time(_)) => match n.whole() {
                Ok(_) => Ok(ExprKind::Num(n)),
                Err(ArithError::Inexact) => {
                    let why = format!("`{s}` is no whole number of nanoseconds, the smallest part of a Time");
                    Err(IrError::error("E-UNIT-ROUND", span, why))
                }
                Err(_) => Err(IrError::error(
                    "E-CLAIM",
                    span,
                    format!("the time `{s}` is more nanoseconds than 128 bits hold"),
                )),
            },
            (None, Ok(n)) if matches!(n.suffix, Suffix::Bytes(_)) => match n.whole() {
                Ok(bytes) => Ok(ExprKind::Int(bytes)),
                Err(ArithError::Inexact) => {
                    let d =
                        IrError::error("E-UNIT-ROUND", span, format!("`{s}`: a byte size is written as a whole one"));
                    Err(match n.ratio().and_then(|x| x.exactly(0)) {
                        Ok(bytes) => d.with_edit(span, format!("{bytes}B")),
                        Err(_) => d,
                    })
                }
                Err(_) => Err(too_large(s, span)),
            },
            (None, Ok(n)) => match n.suffix {
                Suffix::Unit(_) if n.float().is_err() => Err(too_large(s, span)),
                Suffix::Word(_) if n.whole().is_err() => {
                    Err(IrError::error("E-CLAIM", span, format!("`{s}`: a number with a width is whole")))
                }
                _ => Ok(ExprKind::Num(n)),
            },
            (None, Err(e)) => Err(no_number(s, &e, span)),
        }
    }

    /// `9.81[m/s²]`: a number and its unit; `None` where `recv` is no number.
    pub(in crate::lower) fn lower_quantity(
        &self,
        recv: &ast::Expr,
        unit: &ast::Expr,
        span: Span,
    ) -> R<Option<ExprKind>> {
        let ast::ExprKind::Num(s) = &recv.kind else { return Ok(None) };
        let n = Num::parse(s).map_err(|e| no_number(s, &e, recv.span))?;
        if n.suffix != Suffix::None {
            let what = format!("`{s}` has a unit already, and takes no other");
            return Err(IrError::error("E-UNIT-MISMATCH", span, what));
        }
        let n = Num { suffix: Suffix::Unit(self.unit(unit)?), ..n };
        if n.float().is_err() { Err(too_large(s, span)) } else { Ok(Some(ExprKind::Num(n))) }
    }

    /// `m/s²` between brackets.
    pub(in crate::lower) fn unit(&self, e: &ast::Expr) -> R<UnitLit> {
        unit_expr(e, &|_| None).map_err(|why| match why {
            NumError::Malformed => {
                IrError::error("E-UNIT-MISMATCH", e.span, "a unit is a product of units: `kg*m/s^2`")
            }
            other => no_number(self.prog.snippet(e.span), &other, e.span),
        })
    }
}

fn too_large(s: &str, span: Span) -> IrError {
    IrError::error("E-CLAIM", span, format!("the number `{s}` is more than 128 bits hold"))
}

/// Why the text `s` at `span` is no number, or no unit.
fn no_number(s: &str, why: &NumError, span: Span) -> IrError {
    match why {
        NumError::Malformed => IrError::error("E-PARSE-LEX", span, format!("`{s}` is no number")),
        NumError::TooLarge => too_large(s, span),
        NumError::UnknownSuffix { suffix, nearest } => {
            let d = IrError::error("E-NAME-UNKNOWN", span, format!("`{suffix}` is no unit"));
            match nearest {
                Some(near) => d.with_edit(span, s.replacen(suffix.as_str(), near, 1)),
                None => d,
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
