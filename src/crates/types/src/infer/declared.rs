//! What a program declares in the braces of a type, called on a value: `b.count()`, and as a statement on a place that
//! it changes, `b.clear(3);`.

use super::Body;
use super::say::Why;
use crate::ty::{Type, TypeArg, erase};
use crate::{Called, Member};
use spec_lang_diag::Diag;
use spec_lang_ir::{Arg, DeclRef, Expr, Mode, MutOp, Param, Place, Ty, TypeId, slots_of};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// The member `name` of the declared type `t`.
    pub(super) fn member_of(&self, t: &Type, name: &str) -> Option<DeclRef> {
        if let Type::Named(ty, _) = t { self.p.member(*ty, name) } else { None }
    }

    /// `recv.name(args)`, where `d` is that member of its type.
    #[inline(never)]
    pub(super) fn member_as_value(
        &mut self,
        e: &'p Expr,
        recv: &'p Expr,
        t: &Type,
        d: DeclRef,
        args: &'p [Arg],
    ) -> Type {
        let call = Span { lo: recv.span.hi, ..e.span };
        let own = match self.takes_first(d, t, args, call) {
            None => return Type::Error,
            Some((Mode::Mut, _)) => {
                let text = format!("`{}` changes the place it is called on: use it as a statement", self.short(d));
                return self.wrong(Diag::error("E-PLACE-ASSIGN", call, text));
            }
            Some((Mode::Val | Mode::Own | Mode::Ref, own)) => own,
        };
        self.set_member(e, Member::Decl(d));
        if !own.is_empty() {
            self.it.typed.insts.insert(e.id, own.clone());
        }
        let (_, result) = signature(self.p, d);
        self.gives(d, result, &own, call)
    }

    /// `place.name(args);`.
    #[inline(never)]
    pub(super) fn member_call(&mut self, place: &'p Place, name: &'p str, args: &'p [Arg], span: Span) {
        let t = self.place(place);
        let t = self.known(&t);
        if let Some(d) = self.member_of(&t, name) {
            match self.takes_first(d, &t, args, span) {
                None => {}
                Some((Mode::Mut, own)) => {
                    let (_, result) = signature(self.p, d);
                    let gives = self.gives(d, result, &own, span);
                    self.it.typed.calls.insert((span.file, span.lo), Called { decl: d, on: t, own, gives });
                }
                Some((Mode::Val | Mode::Own | Mode::Ref, _)) => {
                    let text = format!("`{name}` changes nothing, and nobody takes what it gives");
                    self.wrong(Diag::error("E-TYPE-MISMATCH", span, text));
                }
            }
            return;
        }
        let op = match name {
            "push" => MutOp::Push,
            "insert" => MutOp::Insert,
            "remove" => MutOp::Remove,
            _ => {
                args.iter().for_each(|a| {
                    self.synth(&a.value);
                });
                if t != Type::Error {
                    let text = format!("{} has no `{name}`", self.text(&t));
                    self.wrong(Diag::error("E-TYPE-MISMATCH", place.span, text));
                }
                return;
            }
        };
        if let Some(n) = args.iter().find_map(|a| a.name.as_ref().map(|n| (n, a.span))) {
            self.wrong(Diag::error("E-TYPE-ARITY", n.1, format!("`{}:` names no parameter here", n.0)));
        }
        if t != Type::Error {
            self.it.typed.changes.insert((span.file, span.lo), op);
        }
        self.mutate(place, &t, op, args.iter().map(|a| &a.value).collect(), span);
    }

    /// How the member `d` takes the value it is called on, a `t`, and what its type parameters stand for; its other
    /// arguments are typed. `None` when it cannot be called on one, or an argument is wrong.
    fn takes_first(&mut self, d: DeclRef, t: &Type, args: &'p [Arg], call: Span) -> Option<(Mode, Vec<TypeArg>)> {
        let (params, _) = signature(self.p, d);
        let generics = match d {
            DeclRef::Fn(f) => &self.p.func(f).generics[..],
            DeclRef::Rule(r) => &self.p.rule(r).generics[..],
            _ => &[],
        };
        let own = self.type_args(d, generics, &[], call);
        let on = params.first().filter(|x| {
            let first = erase(self.p, &x.ty, &own);
            self.unify(&first, t)
        });
        let Some(on) = on else {
            args.iter().for_each(|a| {
                self.synth(&a.value);
            });
            let info = self.p.info(d);
            let text = format!("`{}` takes no {} first, so it is not called on one", info.name, self.text(t));
            self.wrong(Diag::error("E-TYPE-MISMATCH", call, text).with_note(format!("write `{}(..)`", info.name)));
            return None;
        };
        self.others(&self.p.info(d).name, &params[1..], args, &own, call).then_some((on.mode, own))
    }

    /// The arguments behind the first one; whether each is right.
    fn others(&mut self, of: &'p str, params: &'p [Param], args: &'p [Arg], own: &[TypeArg], call: Span) -> bool {
        let names: Vec<&str> = params.iter().map(|x| x.name.as_str()).collect();
        let slots = match slots_of(&names, args.iter().map(|a| (a.name.as_deref(), a.span))) {
            Ok(slots) => slots,
            Err(d) => {
                self.wrong(d);
                return false;
            }
        };
        let errors = self.it.errors.len();
        for (a, slot) in args.iter().zip(&slots) {
            let x = &params[*slot];
            let why = Why::Argument { name: &x.name, of };
            let want = self.wanted(&x.ty, own, why, a.value.span);
            self.check(&a.value, &want, why);
        }
        for (i, x) in params.iter().enumerate() {
            if x.default.is_none() && !slots.contains(&i) {
                self.wrong(Diag::error("E-TYPE-ARITY", call, format!("missing argument `{}`", x.name)));
            }
        }
        self.it.errors.len() == errors
    }

    /// `s.live(Frame)`.
    pub(super) fn live_values(&mut self, world: &'p Expr, ty: TypeId) -> Type {
        let t = self.synth(world);
        let t = self.known(&t);
        if !matches!(t, Type::World(_) | Type::Error) {
            let what = "`live` asks a world of a trace: `t.states.all(s => s.live(T) ..)`";
            return self
                .wrong(Diag::error("E-TYPE-MISMATCH", world.span, what).with_expected("a world", self.text(&t)));
        }
        Type::list(erase(self.p, &Ty::Named(ty, Vec::new()), &[]))
    }

    /// `count` of `Bitmap.count`.
    fn short(&self, d: DeclRef) -> &'p str {
        let name = &self.p.info(d).name;
        name.rsplit('.').next().unwrap_or(name)
    }
}

/// The parameters and the written result; a law or a test in the braces of a type is not called.
pub(crate) fn signature(p: &spec_lang_ir::Program, d: DeclRef) -> (&[Param], Option<&Ty>) {
    match d {
        DeclRef::Fn(f) => (&p.func(f).params, p.func(f).result.as_ref()),
        DeclRef::Rule(r) => (&p.rule(r).params, p.rule(r).result.as_ref()),
        _ => (&[], None),
    }
}
