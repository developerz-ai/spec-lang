//! Generic declarations. Each list of type arguments a declaration is used with gives a declaration of its own, made
//! when something first names it and appended behind the program's. The generic one stays under its id, empty. What the
//! program names of core is made the same way, with no arguments.

use super::{Lowerer, id32};
use crate::ty::LTy;
use spec_lang_ir as ir;
use spec_lang_ir::{Brand, FnId, RuleId, Ty, TyArg, TypeId};
use spec_lang_types::{Type, TypeArg, erase};
use std::collections::BTreeMap;

/// How many a program may have. The typer refuses the recursion that would have no end; this is the net below it.
const MOST: usize = 10_000;

/// What is made on demand, by number.
#[derive(Debug, Default)]
pub(crate) struct Instances {
    pub(crate) types: Vec<(TypeId, Vec<TypeArg>)>,
    pub(crate) fns: Vec<(FnId, Vec<TypeArg>)>,
    pub(crate) rules: Vec<(RuleId, Vec<TypeArg>)>,
    /// The id of the first rule among them.
    pub(crate) first_rule: u32,
    type_ids: BTreeMap<(TypeId, Vec<TypeArg>), TypeId>,
    fn_ids: BTreeMap<(FnId, Vec<TypeArg>), FnId>,
    rule_ids: BTreeMap<(RuleId, Vec<TypeArg>), RuleId>,
}

impl Instances {
    pub(crate) fn too_many(&self) -> bool {
        self.types.len() + self.fns.len() + self.rules.len() > MOST
    }
}

impl Lowerer<'_> {
    /// What an id is of. What has another number here than in the program, or none, goes by its name: a type of a library,
    /// and any that is built in, which only a type parameter stands for.
    pub(crate) fn brand(&self, of: &Type) -> Brand {
        match of {
            Type::Param(i) => match self.targs.get(*i as usize).and_then(TypeArg::ty) {
                Some(known) => self.brand(known),
                None => Brand::Param(*i),
            },
            Type::Named(t, _) if *t < self.prog.core.ids.first_type => Brand::Type(*t),
            Type::Named(t, _) => Brand::Name(self.prog.ty(*t).info.name.clone()),
            _ => Brand::Name(of.text(self.prog)),
        }
    }

    /// The id here of the type `t` with `args`, which stand for no parameter themselves.
    pub(crate) fn type_instance(&mut self, t: TypeId, args: Vec<TypeArg>) -> TypeId {
        let first = self.prog.core.ids.first_type;
        if args.is_empty() && t < first {
            return t;
        }
        let made = &mut self.instances;
        *made.type_ids.entry((t, args)).or_insert_with_key(|key| {
            made.types.push(key.clone());
            TypeId(first.0 + id32(made.types.len() - 1))
        })
    }

    pub(crate) fn fn_instance(&mut self, f: FnId, args: Vec<TypeArg>) -> FnId {
        let first = self.prog.core.ids.first_fn;
        if args.is_empty() && f < first {
            return f;
        }
        let made = &mut self.instances;
        *made.fn_ids.entry((f, args)).or_insert_with_key(|key| {
            made.fns.push(key.clone());
            FnId(first.0 + id32(made.fns.len() - 1))
        })
    }

    pub(crate) fn rule_instance(&mut self, r: RuleId, args: Vec<TypeArg>) -> RuleId {
        if args.is_empty() {
            return r;
        }
        let made = &mut self.instances;
        *made.rule_ids.entry((r, args)).or_insert_with_key(|key| {
            made.rules.push(key.clone());
            RuleId(made.first_rule + id32(made.rules.len() - 1))
        })
    }

    /// `f` with these arguments for the parameters of the declaration that is read.
    pub(crate) fn with_args<T>(&mut self, args: Vec<TypeArg>, f: impl FnOnce(&mut Self) -> T) -> T {
        let own = std::mem::replace(&mut self.targs, args);
        let out = f(self);
        self.targs = own;
        out
    }

    /// The program's declaration of a type here, and its arguments.
    pub(crate) fn declared(&self, t: TypeId) -> (TypeId, &[TypeArg]) {
        let made = t.0.checked_sub(self.prog.core.ids.first_type.0).and_then(|i| self.instances.types.get(i as usize));
        made.map_or((t, &[]), |(t, args)| (*t, args))
    }

    /// `ty`, written in the declaration of the type `of` here.
    pub(crate) fn field(&mut self, of: TypeId, ty: &Ty) -> LTy {
        let t = erase(self.prog, ty, self.declared(of).1);
        self.lty(&t).unwrap_or(LTy::Never)
    }

    /// `args` of a use, with what the parameters of the declaration that holds it stand for.
    pub(crate) fn closed(&self, args: &[TypeArg]) -> Vec<TypeArg> {
        args.iter().map(|a| a.subst(&self.targs)).collect()
    }

    /// What the type parameters of the declaration being lowered stand for, as types that are written.
    pub(crate) fn written_args(&self) -> Vec<TyArg> {
        written(&self.targs)
    }
}

/// The typer let through no argument that cannot be written.
pub(crate) fn written(args: &[TypeArg]) -> Vec<TyArg> {
    args.iter().map(|a| a.written().unwrap_or(TyArg::Ty(Ty::Unit))).collect()
}

/// Whether a value of type `t` is checked for more than being one: an instance is one declaration for every claim its
/// arguments could have, so it would check none.
pub(crate) fn is_claimed(prog: &ir::Program, t: &Ty) -> bool {
    let (inner, claims) = ir::open(prog, t);
    !claims.is_empty()
        || matches!(*inner, Ty::Range(_) | Ty::Len(..))
        || inner.inside().into_iter().any(|t| is_claimed(prog, t))
}
