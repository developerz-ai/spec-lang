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

/// What the type parameters of a declaration stand for. `Page[Score]` and `Page[Int]` have the same values, and one asks
/// more of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Args {
    /// As the types of values.
    pub(crate) of: Vec<TypeArg>,
    /// As they are written. For a `fn` and a rule one without a claim is the type of its values, whatever it is called; a
    /// type keeps the name, for a value is drawn again where the same type is written.
    pub(crate) said: Vec<TyArg>,
}

impl Args {
    pub(crate) fn plain(of: Vec<TypeArg>) -> Args {
        Args { said: of.iter().map(written).collect(), of }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.of.is_empty()
    }

    /// Whether they say no more than the types of the values.
    pub(crate) fn is_plain(&self) -> bool {
        self.of.iter().map(written).eq(self.said.iter().cloned())
    }
}

/// What is made on demand, by number.
#[derive(Debug, Default)]
pub(crate) struct Instances {
    pub(crate) types: Vec<(TypeId, Args)>,
    pub(crate) fns: Vec<(FnId, Args)>,
    pub(crate) rules: Vec<(RuleId, Args)>,
    /// The id of the first rule among them.
    pub(crate) first_rule: u32,
    type_ids: BTreeMap<(TypeId, Args), TypeId>,
    fn_ids: BTreeMap<(FnId, Args), FnId>,
    rule_ids: BTreeMap<(RuleId, Args), RuleId>,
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
            Type::Param(i) => match self.targs.of.get(*i as usize).and_then(TypeArg::ty) {
                Some(known) => self.brand(known),
                None => Brand::Param(*i),
            },
            Type::Named(t, _) if *t < self.prog.core.ids.first_type => Brand::Type(*t),
            Type::Named(t, _) => Brand::Name(self.prog.ty(*t).info.name.clone()),
            _ => Brand::Name(of.text(self.prog)),
        }
    }

    /// The id here of the type `t` with `args`, which stand for no parameter themselves.
    pub(crate) fn type_instance(&mut self, t: TypeId, args: Args) -> TypeId {
        let first = self.prog.core.ids.first_type;
        if args.is_empty() && t < first {
            return t;
        }
        if !args.is_plain() {
            // What it is a view of comes first, and so has the shorter name.
            self.type_instance(t, Args::plain(args.of.clone()));
        }
        let made = &mut self.instances;
        *made.type_ids.entry((t, args)).or_insert_with_key(|key| {
            made.types.push(key.clone());
            TypeId(first.0 + id32(made.types.len() - 1))
        })
    }

    /// Every id that values of `t` have here by now: its own, or one for each list of arguments it was named with.
    pub(crate) fn instances_of(&self, t: TypeId) -> Vec<TypeId> {
        let first = self.prog.core.ids.first_type;
        if t < first && self.prog.ty(t).generics.is_empty() {
            return vec![t];
        }
        let made = (first.0..).map(TypeId).zip(&self.instances.types);
        made.filter(|(_, (of, args))| *of == t && args.is_plain()).map(|(id, _)| id).collect()
    }

    pub(crate) fn fn_instance(&mut self, f: FnId, args: Args) -> FnId {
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

    pub(crate) fn rule_instance(&mut self, r: RuleId, args: Args) -> RuleId {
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
    pub(crate) fn with_args<T>(&mut self, args: Args, f: impl FnOnce(&mut Self) -> T) -> T {
        let own = std::mem::replace(&mut self.targs, args);
        let out = f(self);
        self.targs = own;
        out
    }

    /// The program's declaration of a type here, and its arguments. None of `t` that is the type of a value has a claim.
    pub(crate) fn declared(&self, t: TypeId) -> (TypeId, Option<&Args>) {
        let made = t.0.checked_sub(self.prog.core.ids.first_type.0).and_then(|i| self.instances.types.get(i as usize));
        made.map_or((t, None), |(t, args)| (*t, Some(args)))
    }

    /// `ty`, written in the declaration of the type `of` here.
    pub(crate) fn field(&mut self, of: TypeId, ty: &Ty) -> LTy {
        let t = erase(self.prog, ty, self.declared(of).1.map_or(&[], |args| &args.of));
        self.lty(&t).unwrap_or(LTy::Never)
    }

    /// `args` that the typer found, with what the parameters of the declaration that holds them stand for.
    pub(crate) fn closed(&self, args: &[TypeArg]) -> Vec<TypeArg> {
        args.iter().map(|a| a.subst(&self.targs.of)).collect()
    }

    /// The arguments of a type that is written in the declaration being lowered.
    pub(crate) fn as_said(&self, args: &[TyArg]) -> Args {
        Args { said: args.iter().map(|a| a.subst(&self.targs.said)).collect(), ..self.given(args) }
    }

    /// `args` that are written in the declaration being lowered.
    pub(crate) fn given(&self, args: &[TyArg]) -> Args {
        let of = args.iter().map(|a| spec_lang_types::arg(self.prog, a, &self.targs.of)).collect();
        self.said(of, args.iter().map(|a| Some(a.subst(&self.targs.said))))
    }

    /// The arguments of the call `e`: `written` in it, or those that the typer found.
    pub(crate) fn called(&self, e: &ir::Expr, written: &[TyArg]) -> Args {
        if !written.is_empty() {
            return self.given(written);
        }
        let found = self.typed.inst(e);
        self.said(self.closed(found), found.iter().map(|a| Some(a.written()?.subst(&self.targs.said))))
    }

    fn said(&self, of: Vec<TypeArg>, said: impl Iterator<Item = Option<TyArg>>) -> Args {
        let is_claimed = |a: &TyArg| a.ty().is_some_and(|t| is_claimed(self.prog, t));
        let said = of.iter().zip(said).map(|(of, said)| said.filter(is_claimed).unwrap_or_else(|| written(of)));
        Args { said: said.collect(), of }
    }
}

/// The typer let through no argument that cannot be written.
fn written(arg: &TypeArg) -> TyArg {
    arg.written().unwrap_or(TyArg::Ty(Ty::Unit))
}

/// Whether a value of type `t` is checked for more than being one.
pub(crate) fn is_claimed(prog: &ir::Program, t: &Ty) -> bool {
    let (inner, claims) = ir::open(prog, t);
    !claims.is_empty()
        || matches!(*inner, Ty::Range(_) | Ty::Len(..))
        || inner.inside().into_iter().any(|t| is_claimed(prog, t))
}
