//! The type of an expression. A declared type ([`spec_lang_ir::Ty`]) keeps its claims; this one has none, so two are
//! equal when a value of one can stand for the other (`docs/idea/03-types-and-claims.md`).

use spec_lang_ir::num::{Dim, DimAtom, Word};
use spec_lang_ir::{Brand, Field, ModuleId, Program, RuleId, Scale, Size, TraceSet, Ty, TyArg, TypeDef, TypeId};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Type {
    Unit,
    Bool,
    Text,
    Bytes,
    Time,
    Regex,
    Url,
    Date,
    Token,
    Data,
    /// A whole number, and its unit or currency.
    Int(Dim),
    Word(Word),
    Decimal(Scale, Dim),
    Float(Dim),
    /// The n-th generic parameter of the declaration.
    Param(u32),
    Named(TypeId, Vec<TypeArg>),
    /// An id of what is inside: a declared type, a [`Type::Brand`] or a parameter.
    Id(Box<Type>),
    /// What `Id[User]` is of where no type is called `User`. It stands nowhere else.
    Brand(String),
    Option(Box<Type>),
    List(Box<Type>),
    Set(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    /// `all(a: .., b: ..)`: a tuple whose parts have names.
    Group(Vec<(String, Type)>),
    RangeOf(Box<Type>),
    Func(Vec<Type>, Box<Type>),
    Atomic(Box<Type>),
    /// What it holds, and how many: a [`Type::Size`].
    Array(Box<Type>, Box<Type>),
    /// A number that stands where a type does: what a value parameter is. No expression is of it.
    Size(Size),
    /// `try_call(x)`, and the reply of a step.
    Result(Box<Type>),
    /// What a `try_call` caught.
    Failure,
    /// An event of a trace over these rules, those they cause included; so are the next three.
    Event(Vec<RuleId>),
    Reply(Vec<RuleId>),
    Step(Vec<RuleId>),
    Trace(Vec<RuleId>),
    /// The value of every state, read from this module.
    World(ModuleId),
    /// `fail` and `return`: no value.
    Never,
    /// Not known yet. Only while a declaration is typed.
    Var(u32),
    /// Already reported: equal to everything.
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeArg {
    /// A type, or the number of a value parameter: then a [`Type::Size`], so that both are found the same way.
    Ty(Type),
    Dim(Dim),
}

impl Type {
    pub const fn int() -> Type {
        Type::Int(Dim::NONE)
    }

    pub fn option(of: Type) -> Type {
        Type::Option(Box::new(of))
    }

    pub fn list(of: Type) -> Type {
        Type::List(Box::new(of))
    }

    pub fn func(params: Vec<Type>, result: Type) -> Type {
        Type::Func(params, Box::new(result))
    }

    /// This type with other ones inside. Where `f` gives a type, that one stands there; where it gives none, what is
    /// inside is looked at.
    pub(crate) fn map(&self, f: &dyn Fn(&Type) -> Option<Type>) -> Type {
        if let Some(t) = f(self) {
            return t;
        }
        let one = |t: &Type| Box::new(t.map(f));
        let all = |ts: &[Type]| ts.iter().map(|t| t.map(f)).collect();
        match self {
            Type::Named(id, args) => Type::Named(*id, args.iter().map(|a| a.map(f)).collect()),
            Type::Id(t) => Type::Id(one(t)),
            Type::Option(t) => Type::Option(one(t)),
            Type::List(t) => Type::List(one(t)),
            Type::Set(t) => Type::Set(one(t)),
            Type::Map(k, v) => Type::Map(one(k), one(v)),
            Type::Tuple(ts) => Type::Tuple(all(ts)),
            Type::Group(ts) => Type::Group(ts.iter().map(|(n, t)| (n.clone(), t.map(f))).collect()),
            Type::RangeOf(t) => Type::RangeOf(one(t)),
            Type::Func(params, result) => Type::Func(all(params), one(result)),
            Type::Atomic(t) => Type::Atomic(one(t)),
            Type::Array(t, n) => Type::Array(one(t), one(n)),
            Type::Result(t) => Type::Result(one(t)),
            other => other.clone(),
        }
    }

    /// This type of a generic declaration, where it is called with `args`.
    pub fn subst(&self, args: &[TypeArg]) -> Type {
        self.map(&|t| match t {
            Type::Param(i) => args.get(*i as usize)?.ty().cloned(),
            Type::Id(of) => Some(Type::Id(Box::new(branded(of.subst(args))))),
            Type::Size(n) => Some(size_in(n, args)),
            _ => None,
        })
    }

    /// The type a source would write for it; `None` where none can.
    pub fn written(&self) -> Option<Ty> {
        let one = |t: &Type| Some(Box::new(t.written()?));
        let all = |ts: &[Type]| ts.iter().map(Type::written).collect::<Option<Vec<_>>>();
        Some(match self {
            Type::Unit => Ty::Unit,
            Type::Bool => Ty::Bool,
            Type::Text => Ty::Text,
            Type::Bytes => Ty::Bytes,
            Type::Time => Ty::Time,
            Type::Regex => Ty::Regex,
            Type::Url => Ty::Url,
            Type::Date => Ty::Date,
            Type::Token => Ty::Token,
            Type::Data => Ty::Data,
            Type::Int(unit) => Ty::qty(Ty::Int, unit.clone()),
            Type::Float(unit) => Ty::qty(Ty::Float, unit.clone()),
            Type::Decimal(scale, unit) => Ty::qty(Ty::Decimal(*scale), unit.clone()),
            Type::Word(w) => Ty::Word(*w),
            Type::Param(i) => Ty::Param(*i),
            Type::Id(of) => Ty::Id(of.brand()?),
            Type::Named(id, args) => Ty::Named(*id, args.iter().map(TypeArg::written).collect::<Option<_>>()?),
            Type::Option(t) => Ty::Option(one(t)?),
            Type::List(t) => Ty::List(one(t)?),
            Type::Set(t) => Ty::Set(one(t)?),
            Type::Map(k, v) => Ty::Map(one(k)?, one(v)?),
            Type::Tuple(ts) => Ty::Tuple(all(ts)?),
            Type::RangeOf(t) => Ty::RangeOf(one(t)?),
            Type::Func(params, result) => Ty::Func(all(params)?, one(result)?),
            Type::Atomic(t) => Ty::Atomic(one(t)?),
            Type::Array(t, n) => match &**n {
                Type::Size(n) => Ty::Array(one(t)?, n.clone()),
                _ => return None,
            },
            Type::Group(_)
            | Type::Result(_)
            | Type::Failure
            | Type::Event(_)
            | Type::Reply(_)
            | Type::Step(_)
            | Type::Trace(_)
            | Type::World(_)
            | Type::Brand(_)
            | Type::Never
            | Type::Size(_)
            | Type::Var(_)
            | Type::Error => return None,
        })
    }

    /// What an id of it is written with.
    pub fn brand(&self) -> Option<Brand> {
        Some(match self {
            Type::Named(id, _) => Brand::Type(*id),
            Type::Brand(name) => Brand::Name(name.clone()),
            Type::Param(i) => Brand::Param(*i),
            _ => return None,
        })
    }

    /// Whether `is` holds of this type or of one inside it.
    pub fn any(&self, is: &dyn Fn(&Type) -> bool) -> bool {
        is(self) || self.inside().into_iter().any(|t| t.any(is))
    }

    /// Whether a part of it is told to be wrong, so that nobody knows what it is.
    pub(crate) fn is_unknown(&self) -> bool {
        self.any(&|t| matches!(t, Type::Error))
    }

    /// The types written directly inside this one.
    pub fn inside(&self) -> Vec<&Type> {
        match self {
            Type::Unit
            | Type::Bool
            | Type::Text
            | Type::Bytes
            | Type::Time
            | Type::Regex
            | Type::Url
            | Type::Date
            | Type::Token
            | Type::Data
            | Type::Int(_)
            | Type::Word(_)
            | Type::Decimal(..)
            | Type::Float(_)
            | Type::Param(_)
            | Type::Brand(_)
            | Type::Failure
            | Type::Event(_)
            | Type::Reply(_)
            | Type::Step(_)
            | Type::Trace(_)
            | Type::World(_)
            | Type::Never
            | Type::Size(_)
            | Type::Var(_)
            | Type::Error => Vec::new(),
            Type::Named(_, args) => args.iter().filter_map(TypeArg::ty).collect(),
            Type::Id(t)
            | Type::Option(t)
            | Type::List(t)
            | Type::Set(t)
            | Type::RangeOf(t)
            | Type::Atomic(t)
            | Type::Result(t) => vec![t],
            Type::Map(k, v) | Type::Array(k, v) => vec![k, v],
            Type::Tuple(ts) => ts.iter().collect(),
            Type::Group(ts) => ts.iter().map(|(_, t)| t).collect(),
            Type::Func(params, result) => params.iter().chain([&**result]).collect(),
        }
    }

    /// Whether a value of it holds a tuple whose parts have names, which its text shows: `all(a: f(x), b: g(y))`.
    pub fn names_parts(&self) -> bool {
        self.any(&|t| matches!(t, Type::Group(_)))
    }

    /// Whether a value of it holds a function, which has no `==`, no order and no text.
    pub fn holds_function(&self) -> bool {
        self.any(&|t| matches!(t, Type::Func(..)))
    }
}

impl TypeArg {
    fn map(&self, f: &dyn Fn(&Type) -> Option<Type>) -> TypeArg {
        match self {
            TypeArg::Ty(t) => TypeArg::Ty(t.map(f)),
            TypeArg::Dim(_) => self.clone(),
        }
    }

    pub fn subst(&self, args: &[TypeArg]) -> TypeArg {
        match self {
            TypeArg::Ty(t) => TypeArg::Ty(t.subst(args)),
            TypeArg::Dim(_) => self.clone(),
        }
    }

    pub fn written(&self) -> Option<TyArg> {
        Some(match self {
            TypeArg::Ty(Type::Size(n)) => TyArg::Size(n.clone()),
            TypeArg::Ty(t) => TyArg::Ty(t.written()?),
            TypeArg::Dim(d) => TyArg::Dim(d.clone()),
        })
    }

    pub(crate) fn ty_mut(&mut self) -> Option<&mut Type> {
        match self {
            TypeArg::Ty(t) => Some(t),
            TypeArg::Dim(_) => None,
        }
    }

    pub fn ty(&self) -> Option<&Type> {
        match self {
            TypeArg::Ty(t) => Some(t),
            TypeArg::Dim(_) => None,
        }
    }
}

/// Whether a value of `t` has a Float in it: an id has nothing of what it says which of. `seen`: the types it was asked of
/// already.
pub(crate) fn holds_float(p: &Program, t: &Type, seen: &mut BTreeSet<TypeId>) -> bool {
    if let Type::Id(_) = t {
        return false;
    }
    if let Type::Named(id, args) = t
        && seen.insert(*id)
    {
        let fields: Vec<&Field> = match &p.ty(*id).def {
            TypeDef::Record(fields) => fields.iter().collect(),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).collect(),
            _ => Vec::new(),
        };
        if fields.iter().any(|f| holds_float(p, &erase(p, &f.ty, args), seen)) {
            return true;
        }
    }
    matches!(t, Type::Float(_)) || t.inside().into_iter().any(|t| holds_float(p, t, seen))
}

/// `t` without its claims. `args` stand for the generic parameters of the declaration that writes it; one that has
/// none there stays a parameter.
pub fn erase(p: &Program, t: &Ty, args: &[TypeArg]) -> Type {
    let of = |t: &Ty| Box::new(erase(p, t, args));
    match t {
        Ty::Unit => Type::Unit,
        Ty::Bool => Type::Bool,
        Ty::Int => Type::int(),
        Ty::Text => Type::Text,
        Ty::Bytes => Type::Bytes,
        Ty::Time => Type::Time,
        Ty::Regex => Type::Regex,
        Ty::Url => Type::Url,
        Ty::Date => Type::Date,
        Ty::Token => Type::Token,
        Ty::Data => Type::Data,
        Ty::Float => Type::Float(Dim::NONE),
        Ty::Word(w) => Type::Word(*w),
        Ty::Decimal(scale) => Type::Decimal(*scale, Dim::NONE),
        Ty::Qty(base, unit) => with_unit(erase(p, base, args), dim(unit, args)),
        Ty::Param(i) => match args.get(*i as usize) {
            Some(TypeArg::Ty(t)) => t.clone(),
            _ => Type::Param(*i),
        },
        Ty::Named(id, _) if p.unknown_type == Some(*id) => Type::Error,
        Ty::Named(id, own) => {
            let own: Vec<TypeArg> = own.iter().map(|a| arg(p, a, args)).collect();
            match &p.ty(*id).def {
                TypeDef::Alias(of) => erase(p, of, &own),
                TypeDef::Rules(set) => Type::Event(set.rules.clone()),
                TypeDef::Record(_) | TypeDef::Sum(_) => Type::Named(*id, own),
            }
        }
        Ty::Id(brand) => Type::Id(Box::new(match brand {
            Brand::Type(id) => Type::Named(*id, Vec::new()),
            Brand::Name(name) => Type::Brand(name.clone()),
            Brand::Param(i) => match args.get(*i as usize) {
                Some(TypeArg::Ty(t)) => branded(t.clone()),
                _ => Type::Param(*i),
            },
        })),
        Ty::Option(t) => Type::Option(of(t)),
        Ty::List(t) => Type::List(of(t)),
        Ty::Set(t) => Type::Set(of(t)),
        Ty::Map(k, v) => Type::Map(of(k), of(v)),
        Ty::Tuple(ts) => Type::Tuple(ts.iter().map(|t| erase(p, t, args)).collect()),
        Ty::Range(r) => erase(p, &r.base, args),
        Ty::RangeOf(t) => Type::RangeOf(of(t)),
        Ty::Len(t, ..) | Ty::Where(t, _) | Ty::Replicated(t, _) => erase(p, t, args),
        Ty::Func(params, result) => Type::Func(params.iter().map(|t| erase(p, t, args)).collect(), of(result)),
        Ty::Trace(set) => Type::Trace(steps_of(p, set)),
        Ty::Atomic(t) => Type::Atomic(of(t)),
        Ty::Array(t, n) => Type::Array(of(t), Box::new(size_in(n, args))),
    }
}

/// `t` as what an id is of: a declared type says it by its name alone.
fn branded(t: Type) -> Type {
    if let Type::Named(id, _) = t { Type::Named(id, Vec::new()) } else { t }
}

/// The rules a trace has steps of: those it names, then those they cause.
fn steps_of(p: &Program, set: &TraceSet) -> Vec<RuleId> {
    let mut rules = set.rules.clone();
    rules.extend(p.caused_by(set).into_iter().filter(|r| !set.rules.contains(r)));
    rules
}

pub fn arg(p: &Program, a: &TyArg, args: &[TypeArg]) -> TypeArg {
    match a {
        TyArg::Ty(t) => TypeArg::Ty(erase(p, t, args)),
        TyArg::Dim(d) => TypeArg::Dim(dim(d, args)),
        TyArg::Size(n) => TypeArg::Ty(size_in(n, args)),
    }
}

/// `n` where the value parameters are `args`: the number, or what stands for it until it is known. What is computed from
/// one that is not known is no type anybody could compare: [`Type::Error`], which whoever asks reports.
fn size_in(n: &Size, args: &[TypeArg]) -> Type {
    match n {
        Size::Is(_) => Type::Size(n.clone()),
        Size::Param(i) => match args.get(*i as usize) {
            Some(TypeArg::Ty(t)) => t.clone(),
            _ => Type::Size(n.clone()),
        },
        Size::Op(op, a, b) => match (size_in(a, args), size_in(b, args)) {
            (Type::Size(a), Type::Size(b)) => Type::Size(Size::op(*op, a, b)),
            _ => Type::Error,
        },
    }
}

/// A number with a unit. No other type has one ([`Ty::Qty`]).
fn with_unit(base: Type, unit: Dim) -> Type {
    match base {
        Type::Int(_) => Type::Int(unit),
        Type::Float(_) => Type::Float(unit),
        Type::Decimal(scale, _) => Type::Decimal(scale, unit),
        other => other,
    }
}

/// `d` with the units that stand for its parameters; as it is when an exponent is out of reach.
fn dim(d: &Dim, args: &[TypeArg]) -> Dim {
    let one = |(atom, power): (DimAtom, i32)| match atom {
        DimAtom::Param(i) => match args.get(i as usize) {
            Some(TypeArg::Dim(unit)) => unit.pow(power),
            _ => Dim::product([(atom, power)]),
        },
        DimAtom::Base(_) | DimAtom::Cur(_) | DimAtom::Var(_) => Dim::product([(atom, power)]),
    };
    let product = d.powers().map(one).try_fold(Dim::NONE, |out, part| out.mul(&part?));
    product.unwrap_or_else(|_| d.clone())
}
