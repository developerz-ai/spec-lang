//! Generic declarations: what their type parameters stand for at each use. The arguments of a call say it, or it is
//! written; what stands around the call never does (`docs/idea/30-type-rules.md`, section 4).

use super::{Body, at};
use crate::solve::Solver;
use crate::ty::{Type, TypeArg, arg};
use spec_lang_diag::Diag;
use spec_lang_ir::refs::{Target, refs_of};
use spec_lang_ir::{Bound, DeclInfo, DeclRef, Generic, Param, Program, Size, Ty, TyArg, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// One use of a generic declaration.
pub(super) struct Instance<'p> {
    of: DeclRef,
    args: Vec<TypeArg>,
    said: Said,
    /// The declaration that holds the use, and where in it.
    decl: &'p DeclInfo,
    generics: &'p [Generic],
    at: Option<String>,
    span: Span,
}

/// Who says what the type parameters stand for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    /// The source.
    Written,
    /// The arguments of a call.
    Args,
    /// Those of a `@cases` row. Where they leave a type open, `[] -> 0`, there is no value of it: any would do.
    Row,
}

impl<'p> Body<'_, 'p> {
    /// What the type parameters `generics` of `of` stand for where it is called: what is written, else what the
    /// arguments will say.
    pub(super) fn type_args(
        &mut self,
        of: DeclRef,
        generics: &[Generic],
        written: &[TyArg],
        span: Span,
    ) -> Vec<TypeArg> {
        if generics.is_empty() {
            return Vec::new();
        }
        let (args, said): (Vec<TypeArg>, _) = if written.is_empty() {
            (generics.iter().map(|_| TypeArg::Ty(self.fresh())).collect(), Said::Args)
        } else {
            (written.iter().map(|a| arg(self.p, a, &[])).collect(), Said::Written)
        };
        self.used(of, args.clone(), said, span);
        args
    }

    /// The same of the `@cases` row at `span` of the `fn` `of`.
    pub(super) fn type_args_of_row(&mut self, of: DeclRef, generics: &[Generic], span: Span) -> Vec<TypeArg> {
        let args: Vec<TypeArg> = generics.iter().map(|_| TypeArg::Ty(self.fresh())).collect();
        if !args.is_empty() {
            self.used(of, args.clone(), Said::Row, span);
        }
        args
    }

    /// The declared type `ty`, whatever its type parameters stand for.
    pub(super) fn any_of(&mut self, ty: TypeId) -> Type {
        let args = self.p.ty(ty).generics.iter().map(|_| TypeArg::Ty(self.it.solver.fresh())).collect();
        Type::Named(ty, args)
    }

    /// The generic types that `t` names.
    pub(super) fn instances_in(&mut self, t: &Ty) {
        if let Ty::Named(of, args) = t
            && !args.is_empty()
        {
            let args = args.iter().map(|a| arg(self.p, a, &[])).collect();
            self.used(DeclRef::Type(*of), args, Said::Written, self.decl.name_span);
        }
        t.inside().into_iter().for_each(|t| self.instances_in(t));
    }

    fn used(&mut self, of: DeclRef, args: Vec<TypeArg>, said: Said, span: Span) {
        let at = (!self.at.is_empty()).then(|| at(&self.at));
        self.it.instances.push(Instance { of, args, said, decl: self.decl, generics: self.generics, at, span });
    }
}

impl Instance<'_> {
    /// What is wrong with the use, now that all is known.
    pub(super) fn mistake(&self, p: &Program, solver: &Solver) -> Option<Diag> {
        let names: Vec<&str> = self.generics.iter().map(|g| g.name.as_str()).collect();
        let info = p.info(self.of);
        let declared = match self.of {
            DeclRef::Fn(f) => &p.func(f).generics,
            DeclRef::Rule(r) => &p.rule(r).generics,
            DeclRef::Type(t) => &p.ty(t).generics,
            _ => return None,
        };
        let args: Vec<(&Generic, Type)> =
            declared.iter().zip(&self.args).filter_map(|(g, a)| Some((g, solver.known(a.ty()?)))).collect();
        if args.iter().any(|(_, t)| t.any(&|t| *t == Type::Error)) {
            return None;
        }
        let d = (0..).zip(&args).find_map(|(i, (g, t))| {
            let open = t.any(&|t| matches!(t, Type::Var(_)));
            // Of a value it is what `[]` leaves open: nobody asked.
            let params = match self.of {
                DeclRef::Fn(f) => Some(&p.func(f).params),
                DeclRef::Rule(r) => Some(&p.rule(r).params),
                _ => None,
            };
            let unsaid = |params: &Vec<Param>| self.said != Said::Written && !params.iter().any(|x| mentions(&x.ty, i));
            let open_call = open && self.said != Said::Row;
            // The number a type has says what its values are.
            if open && g.bound == Bound::Int || params.is_some_and(|params| open_call || unsaid(params)) {
                let text = format!("no argument says what `{}` of `{}` stands for", g.name, info.name);
                let all = declared.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", ");
                let form = format!("`{}[{all}](..)`", info.name);
                let note = match self.said {
                    Said::Row => format!("a row does not write it, a test does: {form}"),
                    Said::Args | Said::Written => format!("write it: {form}"),
                };
                return Some(Diag::error("E-TYPE-AMBIG", self.span, text).with_note(note));
            }
            if !open && g.bound != Bound::Int && (t.holds_function() || t.written().is_none()) {
                let text = format!("`{}` of `{}` stands for data", g.name, info.name);
                let found = t.in_words(p, &names);
                return Some(Diag::error("E-TYPE-MISMATCH", self.span, text).with_expected("data", found));
            }
            None
        });
        let d = d.or_else(|| {
            let is_param = |t: &Type| matches!(t, Type::Param(_) | Type::Size(Size::Param(_)));
            let computed = |t: &Type| matches!(t, Type::Size(Size::Op(..)));
            let grows = |t: &Type| computed(t) || !is_param(t) && t.any(&is_param);
            if !args.iter().any(|(_, t)| grows(t)) || !reaches(p, self.of, self.decl) {
                return None;
            }
            let text = format!("`{}` at another type each time it comes back to itself", info.name);
            Some(
                Diag::error("E-DECL-CYCLE", self.span, text)
                    .with_note("so it needs ever more types: hand its own type parameters on as they are"),
            )
        })?;
        let mut d = d.with_decl(p.qualified(self.decl));
        d.at.clone_from(&self.at);
        Some(d)
    }
}

/// Whether a value of type `t` says what the type parameter `i` stands for.
fn mentions(t: &Ty, i: u32) -> bool {
    let is = |n: &Size| *n == Size::Param(i);
    let says = match t {
        Ty::Param(j) => *j == i,
        Ty::Array(_, n) => is(n),
        Ty::Named(_, args) => args.iter().any(|a| matches!(a, TyArg::Size(n) if is(n))),
        _ => false,
    };
    says || t.inside().into_iter().any(|t| mentions(t, i))
}

/// Whether `from`, or what it names, names the declaration `to`.
fn reaches(p: &Program, from: DeclRef, to: &DeclInfo) -> bool {
    let mut seen = BTreeSet::from([from]);
    let mut todo = vec![from];
    while let Some(d) = todo.pop() {
        if std::ptr::eq(p.info(d), to) {
            return true;
        }
        for r in refs_of(p, d) {
            if let Target::Decl(next) = r.to
                && seen.insert(next)
            {
                todo.push(next);
            }
        }
    }
    false
}
