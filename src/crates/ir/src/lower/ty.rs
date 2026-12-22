//! Lowering type expressions.

use super::Lowerer;
use super::cx::{BodyKind, Cx, R};
use super::decl::flatten_bar;
use super::pattern::no_item_names;
use super::scope::Binding;
use crate::error::IrError;
use crate::expr::UnOp;
use crate::ids::*;
use crate::program::TypeDef;
use crate::ty::{Claim, ClaimUse, TraceSet, Ty};
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};
use std::collections::BTreeSet;

impl Lowerer {
    pub(crate) fn lower_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        if self.core
            && let Some(ty) = self.core_ty(m, e)?
        {
            return Ok(ty);
        }
        match &e.kind {
            AK::Name(n) => match n.as_str() {
                "Int" => Ok(Ty::Int),
                "Bool" => Ok(Ty::Bool),
                "Text" => Ok(Ty::Text),
                _ => self.named_ty(m, e),
            },
            AK::Field(..) => self.named_ty(m, e),
            AK::Index(base, args) => {
                let name = base.as_name().unwrap_or("");
                if name == "Trace" {
                    let [arg] = args.as_slice() else {
                        return Err(IrError::error(
                            "E-TYPE-ARITY",
                            e.span,
                            "`Trace[...]` takes one rule set: `Trace[a | b]`",
                        ));
                    };
                    return Ok(Ty::Trace(TraceSet { rules: self.rule_set(m, &arg.value)?, writers: Vec::new() }));
                }
                if let Some(n) = args.iter().find_map(|a| a.name.as_ref()) {
                    let what = format!("the arguments of `{name}` have no names: `{name}[...]` takes them by position");
                    return Err(IrError::error("E-TYPE-ARITY", n.span, what));
                }
                let mut tys = Vec::new();
                for a in args {
                    tys.push(self.lower_ty(m, &a.value)?);
                }
                let arity = |n: usize| {
                    if tys.len() == n {
                        Ok(())
                    } else {
                        Err(IrError::error("E-TYPE-ARITY", e.span, format!("`{name}` takes {n} type argument(s)")))
                    }
                };
                let mut it = tys.clone().into_iter();
                let mut next = || Box::new(it.next().unwrap_or(Ty::Unit));
                match name {
                    "List" => arity(1).map(|()| Ty::List(next())),
                    "Set" => arity(1).map(|()| Ty::Set(next())),
                    "Option" => arity(1).map(|()| Ty::Option(next())),
                    "Map" => arity(2).map(|()| {
                        let k = next();
                        Ty::Map(k, next())
                    }),
                    _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
                }
            }
            AK::Group { args, .. } if args.is_empty() => Ok(Ty::Unit),
            AK::Group { args, trailing_comma } => {
                no_item_names(args)?;
                if let ([one], false) = (args.as_slice(), trailing_comma) {
                    return self.lower_ty(m, &one.value);
                }
                let mut tys = Vec::new();
                for a in args {
                    tys.push(self.lower_ty(m, &a.value)?);
                }
                Ok(Ty::Tuple(tys))
            }
            AK::Binary(AB::Where, base, claim) => {
                let base = self.lower_ty(m, base)?;
                let mut cx = Cx::new(m, BodyKind::Claim);
                cx.push_implicit("self", claim.span);
                let expr = self.lower_expr(&mut cx, claim)?;
                let id = ClaimId(next_id(self.prog.claims.len()));
                self.prog.claims.push(Claim { expr, module: m, self_ty: base.clone() });
                Ok(Ty::Where(Box::new(base), ClaimUse { id, args: Vec::new() }))
            }
            AK::Binary(op @ (AB::RangeIncl | AB::RangeExcl), lo, hi) => {
                let bound = |x: &ast::Expr| {
                    const_int(x)
                        .ok_or_else(|| IrError::unsupported(x.span, "a range type bound that is not a whole number"))
                };
                Ok(Ty::int_range(bound(lo)?, bound(hi)?, *op == AB::RangeIncl))
            }
            _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
        }
    }

    fn named_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        let cx = Cx::new(m, BodyKind::Value);
        match self.binding_of(&cx, e) {
            Some(Ok(Binding::Decl(DeclRef::Type(t)))) => Ok(Ty::Named(t, Vec::new())),
            Some(Ok(_)) => {
                Err(IrError::error("E-NAME-KIND", e.span, format!("`{}` is not a type", self.prog.snippet(e.span))))
            }
            Some(Err(d)) => Err(d),
            None => match e.as_name() {
                Some(n) => Err(self.unknown_name(&cx, n, e.span)),
                None => Err(IrError::unsupported(e.span, "this type")),
            },
        }
    }

    /// `a | b.c | Change`: rules, and rule-set types, flattened; each rule once, where it is first named.
    pub(crate) fn rule_set(&self, m: ModuleId, e: &ast::Expr) -> R<Vec<RuleId>> {
        let cx = Cx::new(m, BodyKind::Value);
        let mut alts = Vec::new();
        flatten_bar(e, &mut alts);
        let mut out = Vec::new();
        for a in alts {
            match self.binding_of(&cx, a) {
                Some(Ok(Binding::Decl(DeclRef::Rule(r)))) => out.push(r),
                Some(Ok(Binding::Decl(DeclRef::Type(t)))) => match &self.prog.ty(t).def {
                    TypeDef::Rules(set) => out.extend(set.rules.iter().copied()),
                    _ => {
                        return Err(IrError::error(
                            "E-NAME-KIND",
                            a.span,
                            "a trace names rules or rule sets, not a type of values",
                        ));
                    }
                },
                Some(Ok(_)) => return Err(IrError::error("E-NAME-KIND", a.span, "not a rule")),
                Some(Err(d)) => return Err(d),
                None => match a.as_name() {
                    Some(n) => return Err(self.unknown_name(&cx, n, a.span)),
                    None => return Err(IrError::unsupported(a.span, "this member of a rule set")),
                },
            }
        }
        let mut seen = BTreeSet::new();
        out.retain(|r| seen.insert(*r));
        Ok(out)
    }
}

/// A whole-number literal, possibly negated.
fn const_int(e: &ast::Expr) -> Option<i128> {
    match &e.kind {
        AK::Num(s) => super::expr::parse_int(s),
        AK::Unary(UnOp::Neg, x) => const_int(x).map(|n| -n),
        _ => None,
    }
}
