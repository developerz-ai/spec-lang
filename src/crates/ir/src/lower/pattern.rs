//! Lowering patterns. A name already in scope compares; a new one binds.

use super::Lowerer;
use super::cx::{Cx, R};
use super::expr::call::{slots_of, written};
use super::names::{Core, Named};
use super::scope::{Binding, LookupError};
use crate::error::IrError;
use crate::expr::*;
use crate::ids::DeclRef;
use crate::name::Name;
use crate::num::Num;
use crate::program::{ERR_TAG, NONE_TAG};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK, UnOp as AU};

impl Lowerer {
    /// Lower a pattern; names it binds are pushed on `cx` and listed in `binds`.
    pub(crate) fn lower_pattern(&mut self, cx: &mut Cx, e: &ast::Expr, binds: &mut Vec<String>) -> R<Pattern> {
        match &e.kind {
            AK::Name(n) if n == "_" => Ok(Pattern::Wild),
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Local) => {
                    cx.reads(n, e.span);
                    Ok(Pattern::Value(Expr::new(ExprKind::Local(Name::new(n)), e.span)))
                }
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
                // Only a variant begins with a capital letter, so this is one that nobody declares.
                Err(LookupError::Unknown) if n.starts_with(char::is_uppercase) => {
                    let d = self.no_variant(cx, n, e.span);
                    let new = "a name that a pattern binds begins with a small letter";
                    Err(if d.edits.is_empty() { d.with_note(new) } else { d })
                }
                Err(LookupError::Unknown) => {
                    self.apart(cx, n, e.span)?;
                    self.push_local(cx, n, false, e.span);
                    binds.push(n.clone());
                    Ok(Pattern::Bind(Name::new(n), e.span))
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
            AK::Binary(op @ (AB::RangeIncl | AB::RangeExcl), lo, hi) => {
                Ok(Pattern::Range { lo: end_of(lo)?, hi: end_of(hi)?, inclusive: *op == AB::RangeIncl, span: e.span })
            }
            AK::Fail(x) => Err(self.fail_pattern(e, x.span)),
            AK::Call(callee, args) => {
                if callee.as_name() == Some("fail") && !cx.is_local("fail", callee.span) {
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
                    Some(Ok(Binding::Decl(DeclRef::Type(ty)))) if self.sigs.contains_key(&Callee::Record(ty)) => {
                        let args = self.pat_args(cx, Callee::Record(ty), args, binds)?;
                        Ok(Pattern::Record { ty, args, span: e.span })
                    }
                    Some(Ok(Binding::Decl(DeclRef::Rule(rule)))) => Ok(Pattern::Call {
                        rule,
                        args: self.pat_args(cx, Callee::Rule(rule), args, binds)?,
                        span: e.span,
                    }),
                    Some(Err(d)) => Err(d),
                    None if callee.as_name().is_some_and(|n| n.starts_with(char::is_uppercase)) => {
                        Err(self.no_variant(cx, callee.as_name().unwrap_or_default(), callee.span))
                    }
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

    fn no_variant(&self, cx: &Cx, name: &str, at: Span) -> IrError {
        let d = IrError::error("E-NAME-UNKNOWN", at, format!("no variant `{name}` in scope"));
        match self.nearest_variant(cx, name) {
            Some(v) => d.with_edit(at, v.clone()).with_note(format!("did you mean `{v}`?")),
            None => d,
        }
    }

    /// The arguments of a constructor's or a rule's pattern. It may leave fields out, but names none that is not there.
    fn pat_args(&mut self, cx: &mut Cx, c: Callee, args: &[ast::Arg], binds: &mut Vec<String>) -> R<Vec<PatArg>> {
        let fields: Vec<&str> = self.sigs.get(&c).into_iter().flatten().map(|(name, _)| name.as_str()).collect();
        slots_of(&fields, written(args))?;
        let mut out = Vec::new();
        for a in args {
            let pattern = if c == Callee::Variant(self.prog.result_type, ERR_TAG) {
                self.lower_error_pattern(cx, &a.value, binds)?
            } else {
                self.lower_pattern(cx, &a.value, binds)?
            };
            out.push(PatArg { name: a.name.as_ref().map(|n| n.name.clone()), pattern });
        }
        Ok(out)
    }

    /// What stands in `Err(..)`. A name after `fail` declares itself, so it is in scope here and compares: one with a
    /// capital is an error's, any other binds whichever error it is.
    fn lower_error_pattern(&mut self, cx: &mut Cx, e: &ast::Expr, binds: &mut Vec<String>) -> R<Pattern> {
        let (word, args) = match &e.kind {
            AK::Call(callee, args) => (&**callee, args.as_slice()),
            _ => (e, &[][..]),
        };
        let name = word.as_name().filter(|n| n.starts_with(char::is_uppercase) && !cx.is_local(n, word.span));
        let Some(name) = name else { return self.lower_pattern(cx, e, binds) };
        let error = self.error_named(cx, name, word.span)?;
        let args = match error.ty {
            Some(t) => self.pat_args(cx, Callee::Record(t), args, binds)?,
            None => {
                let one = |a: &ast::Arg| match &a.name {
                    Some(n) => {
                        Err(IrError::error("E-TYPE-ARITY", n.span, format!("nothing names the data of `{name}`"))
                            .with_note(format!("declare it: `type {name}({}: T);`", n.name)))
                    }
                    None => Ok(PatArg { name: None, pattern: self.lower_pattern(cx, &a.value, binds)? }),
                };
                args.iter().map(one).collect::<R<_>>()?
            }
        };
        Ok(Pattern::Failure { error, args, span: e.span })
    }

    /// `fail(p)` is not a pattern: a reply is `Ok(v)` or `Err(e)` (card, Traces).
    fn fail_pattern(&self, e: &ast::Expr, fail_word: spec_lang_syntax::Span) -> IrError {
        let text = self.prog.snippet(e.span);
        let fixed = text.strip_prefix("fail").map(|rest| format!("Err{rest}")).unwrap_or_else(|| "Err(_)".into());
        IrError::error("E-NAME-KIND", fail_word, "`fail(...)` is not a pattern: a refused reply is `Err(_)`")
            .with_edit(e.span, fixed)
    }
}

/// An end of a range in a pattern: a number that is written.
fn end_of(e: &ast::Expr) -> R<Num> {
    let parsed = match &e.kind {
        AK::Num(text) => Num::parse(text),
        AK::Unary(AU::Neg, x) if let AK::Num(text) = &x.kind => Num::parse(text).map(|n| Num { mant: -n.mant, ..n }),
        _ => return Err(IrError::unsupported(e.span, "an end of a range in a pattern that is not a number")),
    };
    parsed.map_err(|_| IrError::unsupported(e.span, "this number"))
}

/// `(x: a)`: an item of a tuple has a position, not a name.
pub(super) fn no_item_names(items: &[ast::Arg]) -> R<()> {
    match items.iter().find_map(|a| a.name.as_ref()) {
        Some(n) => Err(IrError::error("E-TYPE-ARITY", n.span, "a tuple's items have no names")
            .with_note("take them by position, or declare a record: `type Point(x: Int, y: Int);`")),
        None => Ok(()),
    }
}
