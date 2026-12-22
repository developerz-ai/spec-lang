//! Calls of what a program declares: which parameter an argument is for is known from its name, and its type from
//! the declaration.

use super::Body;
use super::say::Why;
use crate::ty::{Type, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::{Callee, DeclRef, EventDecl, Expr, Field, OnType, Param, Pretend, Program, Ty, TypeDef};
use spec_lang_syntax::Span;

/// What takes an argument: a parameter, or a field.
struct Slot<'p> {
    ty: &'p Ty,
    optional: bool,
    why: Why<'p>,
}

impl<'p> Body<'_, 'p> {
    #[inline(never)]
    pub(super) fn call(&mut self, callee: Callee, args: &'p [Option<Expr>], span: Span) -> Type {
        let p = self.p;
        match callee {
            Callee::Fn(f) => {
                let f = (p.func(f), f);
                self.args(args, params(&f.0.info.name, &f.0.params), span);
                self.it.result(DeclRef::Fn(f.1), f.0.result.as_ref(), &[])
            }
            Callee::Rule(r) => {
                let rule = p.rule(r);
                self.args(args, params(&rule.info.name, &rule.params), span);
                self.it.result(DeclRef::Rule(r), rule.result.as_ref(), &[])
            }
            Callee::Record(ty) | Callee::Variant(ty, _) => {
                let Some((of, fields)) = built(p, callee) else {
                    return self.unsupported(span, "building this value");
                };
                self.args(args, slots(of, fields), span);
                Type::Named(ty, Vec::new())
            }
            Callee::Effect(e) => {
                let Some(op) = p.effect_op(e) else {
                    return self.unsupported(span, "an operation its handler does not have");
                };
                self.args(args, params(&op.name, op.params.as_deref().unwrap_or_default()), span);
                op.result.as_ref().map_or(Type::Unit, |t| erase(p, t, &[]))
            }
            Callee::Word(word) | Callee::OnType(word, OnType::Wrap) => {
                for x in args.iter().flatten() {
                    self.check(x, &Type::int(), Why::Converted(word));
                }
                Type::Word(word)
            }
            Callee::Id | Callee::Token | Callee::OnType(..) => self.unsupported(span, callee.form()),
        }
    }

    /// `placed.emit(order)`: what it is told, its listeners get.
    #[inline(never)]
    pub(super) fn emit(&mut self, event: &'p EventDecl, args: &'p [Option<Expr>], span: Span) -> Type {
        self.args(args, params(&event.info.name, &event.params), span);
        Type::Unit
    }

    /// `FrozenClock(5s)` in `@given`: what the pretend is told.
    pub(super) fn install(&mut self, pretend: &'p Pretend, args: &'p [Option<Expr>], span: Span) {
        self.args(args, params(&pretend.info.name, &pretend.config), span);
    }

    fn args(&mut self, args: &'p [Option<Expr>], slots: impl Iterator<Item = Slot<'p>>, span: Span) {
        for (arg, slot) in args.iter().zip(slots) {
            match arg {
                Some(x) => {
                    let want = erase(self.p, slot.ty, &[]);
                    self.check(x, &want, slot.why);
                }
                None if slot.optional => {}
                None => {
                    self.wrong(Diag::error("E-TYPE-ARITY", span, format!("missing {}", missing(slot.why))));
                }
            }
        }
    }
}

fn missing(why: Why<'_>) -> String {
    match why {
        Why::Field { name, .. } => format!("field `{name}`"),
        Why::Argument { name, .. } => format!("argument `{name}`"),
        _ => "an argument".into(),
    }
}

fn params<'p>(of: &'p str, params: &'p [Param]) -> impl Iterator<Item = Slot<'p>> {
    let one = move |x: &'p Param| (&x.name, &x.ty, x.default.is_some());
    params.iter().map(one).map(move |(name, ty, optional)| Slot { ty, optional, why: Why::Argument { name, of } })
}

fn slots<'p>(of: &'p str, fields: &'p [Field]) -> impl Iterator<Item = Slot<'p>> {
    let slot =
        move |x: &'p Field| Slot { ty: &x.ty, optional: x.default.is_some(), why: Why::Field { name: &x.name, of } };
    fields.iter().map(slot)
}

/// The name and the fields of the record or the variant that `callee` builds. `Ok` and `Err` build none: only a
/// trace gives a reply.
pub(super) fn built(p: &Program, callee: Callee) -> Option<(&str, &[Field])> {
    match callee {
        Callee::Record(ty) => match &p.ty(ty).def {
            TypeDef::Record(fields) => Some((&p.ty(ty).info.name, fields)),
            _ => None,
        },
        Callee::Variant(ty, tag) if ty != p.option_type && ty != p.result_type => match &p.ty(ty).def {
            TypeDef::Sum(variants) => variants.get(tag as usize).map(|v| (v.name.as_str(), v.fields.as_slice())),
            _ => None,
        },
        _ => None,
    }
}
