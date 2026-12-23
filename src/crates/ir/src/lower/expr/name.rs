//! A bare name as a value.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::names::{Core, Named};
use crate::lower::scope::Binding;
use crate::name::Name;
use crate::names::NameTarget;
use crate::program::NONE_TAG;
use spec_lang_syntax::Span;

impl Lowerer {
    pub(super) fn lower_name(&mut self, cx: &mut Cx, n: &str, span: Span) -> R<Expr> {
        if let Some((i, word)) = self.value_param(n) {
            self.record(span, NameTarget::Local(word));
            return Ok(Expr::new(ExprKind::Generic(i), span));
        }
        match self.resolve(cx, n, span) {
            Ok(Named::Local) => {
                cx.reads(n, span);
                Ok(Expr::new(ExprKind::Local(Name::new(n)), span))
            }
            Ok(Named::Bind(b)) => self.lower_binding(cx, b, n, span),
            Ok(Named::Core(Core::True)) => Ok(Expr::new(ExprKind::Bool(true), span)),
            Ok(Named::Core(Core::False)) => Ok(Expr::new(ExprKind::Bool(false), span)),
            Ok(Named::Core(Core::None)) => {
                Ok(Expr::new(ExprKind::Variant { ty: self.prog.option_type, tag: NONE_TAG }, span))
            }
            Ok(Named::Core(_)) => {
                Err(IrError::error("E-NAME-KIND", span, format!("`{n}` is called, not used as a value")))
            }
            Err(why) => Err(self.unresolved(cx, n, span, why)),
        }
    }

    pub(super) fn lower_binding(&mut self, cx: &mut Cx, b: Binding, n: &str, span: Span) -> R<Expr> {
        let kind = match self.scopes.as_value(b) {
            Binding::Decl(DeclRef::Const(c)) => ExprKind::Const(c),
            Binding::Decl(DeclRef::State(s)) => {
                if cx.body == BodyKind::Claim {
                    return Err(IrError::error(
                        "E-EFFECT-KIND",
                        span,
                        format!("a claim reads no state, and `{n}` is one"),
                    ));
                }
                ExprKind::State(s)
            }
            Binding::Variant(t, tag) => {
                if self.sigs.get(&Callee::Variant(t, tag)).is_some_and(|s| !s.is_empty()) {
                    return Err(IrError::error(
                        "E-NAME-KIND",
                        span,
                        format!("variant `{n}` has data: write `{n}(...)`"),
                    ));
                }
                ExprKind::Variant { ty: t, tag }
            }
            Binding::Decl(DeclRef::Fn(_) | DeclRef::Rule(_)) => {
                return Err(IrError::error(
                    "E-NAME-KIND",
                    span,
                    format!("`{n}` is called, not used as a value: write `{n}(...)`"),
                ));
            }
            Binding::Decl(_) | Binding::Module(_) => {
                return Err(IrError::error("E-NAME-KIND", span, format!("`{n}` is not a value")));
            }
        };
        Ok(Expr::new(kind, span))
    }
}
