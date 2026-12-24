//! Patterns to explicit tests and bindings, in the engine's order: depth
//! first, left to right.

use super::{Code, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_ir::Pattern as P;
use spec_lang_syntax::Span;

impl<'p> Code<'_, 'p> {
    /// Compile `p` against a value of type `ty`; bindings are added to scope.
    pub(crate) fn pattern(&mut self, p: &'p ir::Pattern, ty: &LTy, span: Span) -> R<Pat> {
        let mut pat = Pat::default();
        self.pat_at(p, ty, &[], span, &mut pat)?;
        Ok(pat)
    }

    fn pat_at(&mut self, p: &'p ir::Pattern, ty: &LTy, path: &[PathStep], span: Span, out: &mut Pat) -> R<()> {
        let prog = self.low.prog;
        let at = |s: PathStep| -> Vec<PathStep> {
            let mut v = path.to_vec();
            v.push(s);
            v
        };
        if matches!(ty, LTy::Atomic(_)) && !matches!(p, P::Wild) {
            return Err(self.unsupported(span, "a pattern over an `Atomic`: read it by its name"));
        }
        match p {
            P::Wild => Ok(()),
            P::Bind(n, _) => {
                self.bind(n, ty.clone());
                out.steps.push(PatStep::Bind { name: n.to_string(), path: path.to_vec(), ty: ty.clone() });
                Ok(())
            }
            P::Value(e) => {
                let v = self.expr(e)?;
                out.steps.push(PatStep::Equals { path: path.to_vec(), value: v });
                Ok(())
            }
            P::Variant { ty: t, tag, args, .. } => {
                // The instance the value is of; a value that never comes is of none.
                let own = if let LTy::Named(own) = ty { own } else { t };
                // The fields of this variant, each with its type at this use.
                let fields: Vec<(String, LTy)> = if *t == prog.option_type {
                    let inside = match ty {
                        LTy::Option(inside) => (**inside).clone(),
                        _ => LTy::Never,
                    };
                    if *tag == ir::SOME_TAG { vec![("value".into(), inside)] } else { Vec::new() }
                } else if *t == prog.result_type {
                    let result = match ty {
                        LTy::Outcome(given) => (**given).clone(),
                        // Nothing reads the payload: the rules' results need not agree.
                        LTy::Reply(_) if args.iter().all(|a| matches!(a.pattern, P::Wild)) => LTy::Never,
                        LTy::Reply(rules) => match rules.first() {
                            Some(r) => self.low.result(ir::DeclRef::Rule(*r), prog.rule(*r).result.as_ref())?,
                            None => LTy::Never,
                        },
                        _ => LTy::Never,
                    };
                    vec![if *tag == ir::OK_TAG { ("value".into(), result) } else { ("error".into(), LTy::Failure) }]
                } else {
                    let ir::TypeDef::Sum(vs) = &prog.ty(*t).def else {
                        return Err(self.unsupported(span, "a variant pattern on a type that is not a sum"));
                    };
                    let Some(v) = vs.get(*tag as usize) else {
                        return Err(self.unsupported(span, "no such variant"));
                    };
                    v.fields.iter().map(|f| (f.name.to_string(), self.low.field(*own, &f.ty))).collect()
                };
                out.steps.push(PatStep::Tag { path: path.to_vec(), ty: *own, tag: *tag });
                self.pat_args(args, &fields, span, out, |i| {
                    at(PathStep::VariantField { ty: *own, tag: *tag, index: i })
                })
            }
            P::Record { ty: t, args, .. } => {
                let own = if let LTy::Named(own) = ty { own } else { t };
                let ir::TypeDef::Record(declared) = &prog.ty(*t).def else {
                    return Err(self.unsupported(span, "a record pattern on a type that is no record"));
                };
                let fields: Vec<(String, LTy)> =
                    declared.iter().map(|f| (f.name.to_string(), self.low.field(*own, &f.ty))).collect();
                self.pat_args(args, &fields, span, out, |i| at(PathStep::Field { ty: *own, index: i }))
            }
            P::Range { lo, hi, inclusive, span } => {
                let end = |n: &ir::num::Num| match n.whole() {
                    Ok(n) => Ok(Expr::new(ExprKind::Int(n), LTy::Int, *span)),
                    Err(_) => Err(self.unsupported(*span, "a pattern that is a range of anything but whole numbers")),
                };
                let (lo, hi) = (end(lo)?, end(hi)?);
                let (path, by) = (path.to_vec(), Prim::RangeHas);
                out.steps.push(PatStep::Within { path, lo, hi, inclusive: *inclusive, by });
                Ok(())
            }
            P::Tuple(ps, _) => {
                let items = match ty {
                    LTy::Tuple(ts) => ts.clone(),
                    _ => vec![LTy::Never; ps.len()],
                };
                for (i, (q, t)) in ps.iter().zip(items).enumerate() {
                    self.pat_at(q, &t, &at(PathStep::TupleItem(id32(i))), span, out)?;
                }
                Ok(())
            }
            P::Failure { error, args, .. } => {
                let fields: Vec<(String, LTy)> = match error.ty.map(|t| &prog.ty(t).def) {
                    Some(ir::TypeDef::Record(fields)) => {
                        fields.iter().map(|f| (f.name.to_string(), self.low.erase(&f.ty))).collect()
                    }
                    _ => Vec::new(),
                };
                out.steps.push(PatStep::Error { path: path.to_vec(), name: error.name.clone() });
                self.pat_args(args, &fields, span, out, |i| at(PathStep::ErrorData(i)))
            }
            P::Call { rule, args, .. } => {
                let fields: Vec<(String, LTy)> =
                    prog.rule(*rule).params.iter().map(|p| (p.name.to_string(), self.low.erase(&p.ty))).collect();
                out.steps.push(PatStep::Event { path: path.to_vec(), rule: *rule });
                self.pat_args(args, &fields, span, out, |i| at(PathStep::EventArg { rule: *rule, index: i }))
            }
        }
    }

    /// Positional arguments match fields in order, named ones by name.
    fn pat_args(
        &mut self,
        args: &'p [ir::PatArg],
        fields: &[(String, LTy)],
        span: Span,
        out: &mut Pat,
        at: impl Fn(u32) -> Vec<PathStep>,
    ) -> R<()> {
        for (i, a) in args.iter().enumerate() {
            let idx = match &a.name {
                Some(n) => fields.iter().position(|(f, _)| f == n),
                None => Some(i).filter(|i| *i < fields.len()),
            };
            let Some(idx) = idx else {
                return Err(self.unsupported(span, "a pattern for a field that is not there"));
            };
            let path = at(id32(idx));
            self.pat_at(&a.pattern, &fields[idx].1, &path, span, out)?;
        }
        Ok(())
    }
}
