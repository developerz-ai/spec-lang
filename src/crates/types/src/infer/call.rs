//! Calls of what a program declares: which parameter an argument is for is known from its name, and its type from
//! the declaration.

use super::Body;
use super::expr::Goal;
use super::say::Why;
use crate::ty::{Type, TypeArg, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::{
    Callee, CoreHead, DeclRef, EventDecl, Expr, Field, OnType, Param, Pretend, Program, Ty, TyArg, TypeDef, TypeId,
};
use spec_lang_syntax::Span;

/// What takes an argument: a parameter, or a field.
struct Slot<'p> {
    ty: &'p Ty,
    optional: bool,
    why: Why<'p>,
}

impl<'p> Body<'_, 'p> {
    #[inline(never)]
    pub(super) fn call(
        &mut self,
        e: &'p Expr,
        callee: Callee,
        targs: &'p [TyArg],
        args: &'p [Option<Expr>],
        goal: Goal<'_, 'p>,
    ) -> Type {
        let (p, span) = (self.p, e.span);
        match callee {
            Callee::Fn(f) => {
                let d = p.func(f);
                let own = self.type_args(DeclRef::Fn(f), &d.generics, targs, span);
                if !own.is_empty() {
                    self.it.typed.insts.insert(e.id, own.clone());
                }
                self.args(args, params(&d.info.name, &d.params), &own, span);
                self.gives(DeclRef::Fn(f), d.result.as_ref(), &own, span)
            }
            Callee::Rule(r) => {
                let rule = p.rule(r);
                let own = self.type_args(DeclRef::Rule(r), &rule.generics, targs, span);
                if !own.is_empty() {
                    self.it.typed.insts.insert(e.id, own.clone());
                }
                self.args(args, params(&rule.info.name, &rule.params), &own, span);
                self.gives(DeclRef::Rule(r), rule.result.as_ref(), &own, span)
            }
            Callee::Record(ty) | Callee::Variant(ty, _) => {
                let Some((of, fields)) = built(p, callee) else {
                    return self.unsupported(span, "building this value");
                };
                let own = self.type_args(DeclRef::Type(ty), &p.ty(ty).generics, targs, span);
                self.told_by_place(ty, &own, goal);
                self.args(args, slots(of, fields), &own, span);
                Type::Named(ty, own)
            }
            Callee::Effect(e) => {
                let Some(op) = p.effect_op(e) else {
                    return self.unsupported(span, "an operation its handler does not have");
                };
                // Only core has an operation with type parameters: `Id.fresh() -> Id[T]`.
                let own: Vec<Type> = op.generics.iter().map(|_| self.fresh()).collect();
                own.iter().for_each(|of| self.it.ids.push((span, of.clone(), p.qualified(self.decl))));
                let own: Vec<TypeArg> = own.into_iter().map(TypeArg::Ty).collect();
                self.args(args, params(&op.name, op.params.as_deref().unwrap_or_default()), &own, span);
                op.result.as_ref().map_or(Type::Unit, |t| erase(p, t, &own))
            }
            Callee::Word(word) | Callee::OnType(word, OnType::Wrap) => {
                for x in args.iter().flatten() {
                    self.check(x, &Type::int(), Why::Converted(word));
                }
                Type::Word(word)
            }
            Callee::OnType(word, OnType::OfBytes) => {
                let row = p.core.members.get(CoreHead::Word, "of_bytes").and_then(|sig| sig.params.as_deref());
                self.args(args, params("of_bytes", row.unwrap_or_default()), &[], span);
                Type::Word(word)
            }
            Callee::Token => {
                for text in args.iter().flatten() {
                    self.check(text, &Type::Text, Why::Argument { name: "text", of: "Token" });
                }
                Type::Token
            }
            Callee::Id => {
                args.iter()
                    .flatten()
                    .for_each(|n| _ = self.check(n, &Type::int(), Why::Argument { name: "n", of: "Id" }));
                let of = self.fresh();
                self.it.ids.push((span, of.clone(), p.qualified(self.decl)));
                Type::Id(Box::new(of))
            }
        }
    }

    /// What the type arguments of a value of `ty` are where a value of the type `goal` belongs: of `[1, 2]` nobody could
    /// tell that it is an array, nor how many a size that is computed from the number is of.
    fn told_by_place(&mut self, ty: TypeId, own: &[TypeArg], goal: Goal<'_, 'p>) {
        let Some(Type::Named(wanted, args)) = goal.map(|(want, _)| self.it.solver.so_far(want)) else { return };
        if wanted == ty {
            // One that is written and is another is told as every other type that does not fit.
            let told = own.iter().zip(&args).filter_map(|(a, b)| Some((a.ty()?, b.ty()?)));
            told.for_each(|(a, b)| _ = self.it.solver.unify(a, b));
        }
    }

    /// The data of an error that the record type `ty` declares.
    pub(super) fn data(&mut self, ty: TypeId, args: &'p [Option<Expr>], span: Span) {
        if let Some((of, fields)) = built(self.p, Callee::Record(ty)) {
            self.args(args, slots(of, fields), &[], span);
        }
    }

    /// What a call of `d` with these type arguments gives.
    pub(super) fn gives(&mut self, d: DeclRef, written: Option<&Ty>, own: &[TypeArg], span: Span) -> Type {
        let own = &self.found(own);
        let t = self.it.result(d, written, own);
        if own.is_empty() || written.is_some() {
            return t;
        }
        let t = self.it.solver.known(&t);
        if t.any(&|t| matches!(t, Type::Var(_))) {
            let name = &self.p.info(d).name;
            let text = format!("what `{name}` gives is not known here, and it has type parameters");
            return self
                .wrong(Diag::error("E-TYPE-AMBIG", span, text).with_note(format!("write the result of `{name}`")));
        }
        t.subst(own)
    }

    /// `placed.emit(order)`: what it is told, its listeners get.
    #[inline(never)]
    pub(super) fn emit(&mut self, event: &'p EventDecl, args: &'p [Option<Expr>], span: Span) -> Type {
        self.args(args, params(&event.info.name, &event.params), &[], span);
        Type::Unit
    }

    /// `FrozenClock(5s)` in `@given`: what the pretend is told.
    pub(super) fn install(&mut self, pretend: &'p Pretend, args: &'p [Option<Expr>], span: Span) {
        self.args(args, params(&pretend.info.name, &pretend.config), &[], span);
    }

    /// `own` is what the type parameters of the declaration called stand for.
    fn args(&mut self, args: &'p [Option<Expr>], slots: impl Iterator<Item = Slot<'p>>, own: &[TypeArg], span: Span) {
        for (arg, slot) in args.iter().zip(slots) {
            match arg {
                Some(x) => {
                    let want = self.wanted(slot.ty, own, slot.why, x.span);
                    self.check(x, &want, slot.why);
                    self.fits(x, slot.ty);
                }
                None if slot.optional => {}
                None => {
                    self.wrong(Diag::error("E-TYPE-ARITY", span, format!("missing {}", missing(slot.why))));
                }
            }
        }
    }
}

impl<'p> Body<'_, 'p> {
    /// The type arguments `own`, with what is known of them so far.
    pub(super) fn found(&self, own: &[TypeArg]) -> Vec<TypeArg> {
        own.iter().map(|a| a.ty().map_or_else(|| a.clone(), |t| TypeArg::Ty(self.it.solver.known(t)))).collect()
    }

    /// What an argument at `span` has to be for a parameter written `ty`. A size computed from a value parameter that
    /// no argument before it has told is nothing to compare with.
    pub(super) fn wanted(&mut self, ty: &Ty, own: &[TypeArg], why: Why<'_>, span: Span) -> Type {
        // A number that could still be several things stays open: in `Pair(0.5, b: 0.7)` both are what the place of
        // the pair says.
        let so_far = |a: &TypeArg| a.ty().map_or_else(|| a.clone(), |t| TypeArg::Ty(self.it.solver.so_far(t)));
        let own: Vec<TypeArg> = own.iter().map(so_far).collect();
        let is_error = |t: &Type| t.any(&|t| *t == Type::Error);
        let want = erase(self.p, ty, &own);
        if is_error(&want) && !own.iter().filter_map(TypeArg::ty).any(is_error) {
            let (Why::Argument { name, of } | Why::Field { name, of }) = why else { return want };
            let text = format!("how many items `{name}` of `{of}` has is not known here");
            let note = format!("write what the numbers of `{of}` are: `{of}[..](..)`");
            self.wrong(Diag::error("E-TYPE-AMBIG", span, text).with_note(note));
        }
        want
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
