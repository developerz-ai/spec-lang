//! Lowering patterns. A name already in scope compares; a new one binds.

use super::Lowerer;
use super::cx::{Cx, R};
use super::expr::call::{slots_of, written};
use super::names::{Core, Named};
use super::scope::{Binding, LookupError};
use crate::error::IrError;
use crate::expr::*;
use crate::ids::DeclRef;
use crate::program::NONE_TAG;
use spec_lang_syntax::ast::{self, ExprKind as AK, UnOp as AU};

impl Lowerer {
    /// Lower a pattern; names it binds are pushed on `cx` and listed in `binds`.
    pub(crate) fn lower_pattern(&mut self, cx: &mut Cx, e: &ast::Expr, binds: &mut Vec<String>) -> R<Pattern> {
        match &e.kind {
            AK::Name(n) if n == "_" => Ok(Pattern::Wild),
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Local) => Ok(Pattern::Value(Expr::new(ExprKind::Local(n.clone()), e.span))),
                Ok(Named::Bind(Binding::Variant(ty, tag))) => {
                    Ok(Pattern::Variant { ty, tag, args: Vec::new(), span: e.span })
                }
                Ok(Named::Bind(Binding::Decl(DeclRef::Const(_)))) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
                Ok(Named::Core(Core::True | Core::False)) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
                Ok(Named::Core(Core::None)) => {
                    Ok(Pattern::Variant { ty: self.prog.option_type, tag: NONE_TAG, args: Vec::new(), span: e.span })
                }
                Ok(_) => Err(IrError::error("E-NAME-KIND", e.span, format!("`{n}` cannot be a pattern"))),
                Err(LookupError::Ambiguous) => Err(self.unresolved(cx, n, e.span, LookupError::Ambiguous)),
                Err(LookupError::Unknown) => {
                    self.push_local(cx, n, false, e.span);
                    binds.push(n.clone());
                    Ok(Pattern::Bind(n.clone()))
                }
            },
            AK::Num(_) | AK::Text(_) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Unary(AU::Neg, x) if matches!(x.kind, AK::Num(_)) => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Group { args, .. } if args.is_empty() => Ok(Pattern::Value(self.lower_expr(cx, e)?)),
            AK::Group { args, trailing_comma } => {
                no_item_names(args)?;
                if let ([one], false) = (args.as_slice(), trailing_comma) {
                    return self.lower_pattern(cx, &one.value, binds);
                }
                let items = args.iter().map(|a| self.lower_pattern(cx, &a.value, binds));
                Ok(Pattern::Tuple(items.collect::<R<_>>()?, e.span))
            }
            AK::Fail(x) => Err(self.fail_pattern(e, x.span)),
            AK::Call(callee, args) => {
                if callee.as_name() == Some("fail") && !cx.is_local("fail") {
                    return Err(self.fail_pattern(e, callee.span));
                }
                let target = match &callee.kind {
                    AK::Name(n) => match self.resolve(cx, n, callee.span) {
                        Ok(Named::Core(k @ (Core::Some | Core::Ok | Core::Err))) => match self.core_variant(k) {
                            Callee::Variant(t, tag) => Some(Ok(Binding::Variant(t, tag))),
                            _ => None,
                        },
                        _ => self.binding_of(cx, callee),
                    },
                    _ => self.binding_of(cx, callee),
                };
                match target {
                    Some(Ok(Binding::Variant(ty, tag))) => Ok(Pattern::Variant {
                        ty,
                        tag,
                        args: self.pat_args(cx, Callee::Variant(ty, tag), args, binds)?,
                        span: e.span,
                    }),
                    Some(Ok(Binding::Decl(DeclRef::Rule(rule)))) => Ok(Pattern::Call {
                        rule,
                        args: self.pat_args(cx, Callee::Rule(rule), args, binds)?,
                        span: e.span,
                    }),
                    Some(Err(d)) => Err(d),
                    _ => Err(IrError::unsupported(
                        e.span,
                        "this pattern: a variant, a rule call, `fail(...)`, a literal or a name",
                    )),
                }
            }
            _ => Err(IrError::unsupported(
                e.span,
                "this pattern: a variant, a rule call, `fail(...)`, a literal or a name",
            )),
        }
    }

    /// The arguments of a constructor's or a rule's pattern. It may leave fields out, but names none that is not there.
    fn pat_args(&mut self, cx: &mut Cx, c: Callee, args: &[ast::Arg], binds: &mut Vec<String>) -> R<Vec<PatArg>> {
        let fields: Vec<&str> = self.sigs.get(&c).into_iter().flatten().map(|(name, _)| name.as_str()).collect();
        slots_of(&fields, written(args))?;
        let mut out = Vec::new();
        for a in args {
            out.push(PatArg {
                name: a.name.as_ref().map(|n| n.name.clone()),
                pattern: self.lower_pattern(cx, &a.value, binds)?,
            });
        }
        Ok(out)
    }

    /// `fail(p)` is not a pattern: a reply is `Ok(v)` or `Err(e)` (card, Traces).
    fn fail_pattern(&self, e: &ast::Expr, fail_word: spec_lang_syntax::Span) -> IrError {
        let text = self.prog.snippet(e.span);
        let fixed = text.strip_prefix("fail").map(|rest| format!("Err{rest}")).unwrap_or_else(|| "Err(_)".into());
        IrError::error("E-NAME-KIND", fail_word, "`fail(...)` is not a pattern: a refused reply is `Err(_)`")
            .with_edit(e.span, fixed)
    }
}

/// `(x: a)`: an item of a tuple has a position, not a name.
pub(super) fn no_item_names(items: &[ast::Arg]) -> R<()> {
    match items.iter().find_map(|a| a.name.as_ref()) {
        Some(n) => Err(IrError::error("E-TYPE-ARITY", n.span, "a tuple's items have no names")
            .with_note("take them by position, or declare a record: `type Point(x: Int, y: Int);`")),
        None => Ok(()),
    }
}
