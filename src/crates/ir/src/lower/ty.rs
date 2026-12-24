//! Lowering type expressions.

use super::Lowerer;
use super::cx::{BodyKind, Cx, R};
use super::pattern::no_item_names;
use super::scope::Binding;
use crate::core::CoreHead;
use crate::error::IrError;
use crate::expr::{ExprKind, UnOp};
use crate::ids::*;
use crate::names::NameTarget;
use crate::num::{Currency, Num, Ratio, Suffix, Word};
use crate::ty::{Bound, Brand, Claim, ClaimUse, Generic, MOST_ITEMS, RangeTy, Scale, Size, Ty, TyArg, dim_text};
use spec_lang_diag::name_elsewhere;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};

/// More digits after the point than this leave no room before it: `10^38` is the last power of ten in 128 bits.
const MOST_DIGITS: u32 = 38;

impl Lowerer {
    pub(crate) fn lower_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        if let AK::Name(n) = &e.kind
            && let Some(i) = self.generics.iter().position(|g| g.name == *n)
        {
            self.record(e.span, NameTarget::Local(self.generics[i].span));
            return Ok(Ty::Param(next_id(i)));
        }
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
                _ => self.whole_ty(m, e),
            },
            AK::Field(..) => self.whole_ty(m, e),
            AK::Index(base, args) if base.as_name() == Some("Float") => self.float_ty(e, args),
            AK::Index(base, _) if base.as_name() == Some("Int") => {
                Err(IrError::unsupported(e.span, "a unit on an Int: a quantity is a Float"))
            }
            AK::Index(base, args) if matches!(base.as_name(), Some("Decimal" | "Money")) => {
                self.decimal_ty(e, base, args)
            }
            AK::Index(base, args) if base.as_name() == Some("Text") => self.sized_ty(m, e, Ty::Text, args),
            AK::Index(base, args) if base.as_name() == Some("Bytes") => self.sized_ty(m, e, Ty::Bytes, args),
            AK::Index(base, args) => {
                let name = base.as_name().unwrap_or("");
                if name == "Trace" {
                    let set = self.trace_set(m, e, args)?;
                    if !set.writers.is_empty() {
                        let what = "a trace of a state that is no parameter of a law or a `fn`";
                        return Err(IrError::unsupported(e.span, what));
                    }
                    return Ok(Ty::Trace(set));
                }
                if name == "Id" && !self.is_declared(m, base) {
                    let [ast::Arg { name: None, value, .. }] = args.as_slice() else {
                        return Err(IrError::error("E-TYPE-ARITY", e.span, "`Id[...]` takes what it is an id of"));
                    };
                    return Ok(Ty::Id(self.brand(m, value)?));
                }
                if let Some(n) = args.iter().find_map(|a| a.name.as_ref()) {
                    let what = format!("the arguments of `{name}` have no names: `{name}[...]` takes them by position");
                    return Err(IrError::error("E-TYPE-ARITY", n.span, what));
                }
                match name {
                    "Array" => return self.array_ty(m, e, args),
                    "Atomic" => return self.atomic_ty(m, e, args),
                    _ => {}
                }
                if CoreHead::named(name).is_none() && name != "Option" {
                    return match self.named_ty(m, base)? {
                        // A name for the type before it, an alias, takes arguments like any other.
                        Ty::Named(t, _) => {
                            let generics = self.prog.ty(t).generics.clone();
                            Ok(Ty::Named(t, self.type_args(m, &generics, args, base, e.span)?))
                        }
                        _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
                    };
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
                    // A type the language has, with arguments that do not run: a size, a brand, the digits kept.
                    _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
                }
            }
            AK::Arrow(..) if !(self.core || self.functions) => {
                Err(IrError::unsupported(e.span, "the type of a function outside a `fn`"))
            }
            AK::Arrow(params, result) => {
                let params = match &params.kind {
                    AK::Group { args, .. } if args.len() != 1 => {
                        no_item_names(args)?;
                        args.iter().map(|a| self.lower_ty(m, &a.value)).collect::<R<_>>()?
                    }
                    _ => vec![self.lower_ty(m, params)?],
                };
                Ok(Ty::Func(params, Box::new(self.lower_ty(m, result)?)))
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
                self.claimed(m, base, claim)
            }
            AK::Binary(op @ (AB::RangeIncl | AB::RangeExcl), lo, hi) => {
                let ((base, lo), (other, hi)) = (self.bound(m, lo)?, self.bound(m, hi)?);
                let base = match (base, other) {
                    (Ty::Float, Ty::Int) | (Ty::Int, Ty::Float) => Ty::Float,
                    (base, other) if base == other => base,
                    _ => {
                        let what = "the bounds of this range are of two types";
                        return Err(IrError::error("E-TYPE-MISMATCH", e.span, what));
                    }
                };
                Ok(Ty::Range(Box::new(RangeTy { base, lo, hi, inclusive: *op == AB::RangeIncl })))
            }
            // `[Int]` of Rust, Swift and Haskell.
            AK::List(items) if items.len() == 1 => {
                let of = self.prog.snippet(items[0].value.span);
                let d = IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)));
                Err(d.with_edit(e.span, format!("List[{of}]")).with_note("a list of them is `List[Int]`"))
            }
            // `Text | none` of TypeScript and Python.
            AK::Binary(AB::Bar, of, none) if none.as_name().is_some_and(is_nothing) => {
                let d = IrError::error("E-NAME-KIND", none.span, "a value that may be missing has a type of its own");
                let of = self.prog.snippet(of.span);
                Err(d.with_edit(e.span, format!("Option[{of}]")).with_note("`Option[T]` is `Some(v)` or `none`"))
            }
            _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
        }
    }

    /// `base where claim`.
    pub(super) fn claimed(&mut self, m: ModuleId, base: Ty, claim: &ast::Expr) -> R<Ty> {
        let mut cx = Cx::new(m, BodyKind::Claim);
        cx.push_implicit("self", claim.span);
        let expr = self.lower_expr(&mut cx, claim)?;
        let id = ClaimId(next_id(self.prog.claims.len()));
        self.prog.claims.push(Claim { expr, module: m, self_ty: base.clone() });
        let args = self.generics.iter().enumerate().map(|(i, g)| g.itself(next_id(i))).collect();
        Ok(Ty::Where(Box::new(base), ClaimUse { id, args }))
    }

    /// A bound of a range type: a literal or a constant that is one, possibly negated, or a whole number computed from
    /// such. With the type it bounds.
    fn bound(&self, m: ModuleId, e: &ast::Expr) -> R<(Ty, Ratio)> {
        if let AK::Unary(UnOp::Neg, x) = &e.kind {
            let (base, n) = self.bound(m, x)?;
            let n = Ratio::ZERO.sub(n).map_err(|_| IrError::error("E-CLAIM", e.span, "a bound beyond 128 bits"))?;
            return Ok((base, n));
        }
        let no_bound =
            || IrError::unsupported(e.span, format!("`{}` as a bound of a range", self.prog.snippet(e.span)));
        let literal = self.const_text(m, e, |_, e| match &e.kind {
            AK::Num(s) => Num::parse(s).ok().as_ref().and_then(bound_of).map(Some).ok_or_else(no_bound),
            AK::Index(x, args) if args.len() == 1 => match self.lower_quantity(x, &args[0].value, e.span)? {
                Some(ExprKind::Num(n)) => bound_of(&n).map(Some).ok_or_else(no_bound),
                _ => Ok(None),
            },
            _ => Ok(None),
        })?;
        match literal {
            Some(bound) => Ok(bound),
            None => Ok((Ty::Int, Ratio::from(self.const_int(m, e)?))),
        }
    }

    /// `Text[1..=200]`, `Text[6]`, `Bytes[16]`: a text or bytes by their size, which counts code points or bytes as `size`
    /// does.
    fn sized_ty(&self, m: ModuleId, e: &ast::Expr, of: Ty, args: &[ast::Arg]) -> R<Ty> {
        let is_text = of == Ty::Text;
        let [ast::Arg { name: None, value, .. }] = args else {
            let form = if is_text { "`Text[1..=200]`" } else { "`Bytes[16]`" };
            let what = format!("`{}[..]` takes the sizes it may have: {form}", if is_text { "Text" } else { "Bytes" });
            return Err(IrError::error("E-TYPE-ARITY", e.span, what));
        };
        let (lo, hi) = match &value.kind {
            AK::Binary(AB::RangeIncl, lo, hi) => (self.const_int(m, lo)?, self.const_int(m, hi)?),
            AK::Binary(AB::RangeExcl, lo, hi) => (self.const_int(m, lo)?, self.const_int(m, hi)?.saturating_sub(1)),
            _ => {
                let size = self.const_int(m, value)?;
                (size, size)
            }
        };
        if lo < 0 || hi < lo {
            let what = if is_text { "no text has" } else { "no bytes have" };
            let what = format!("{what} a size of `{}`", self.prog.snippet(value.span));
            return Err(IrError::error("E-CLAIM", value.span, what));
        }
        if hi > i128::from(u32::MAX) {
            return Err(IrError::error("E-CLAIM", value.span, "a size is at most 4294967295, 32 bits"));
        }
        Ok(Ty::Len(Box::new(of), Size::Is(lo), Size::Is(hi)))
    }

    /// `Float[m/s]`. A value counts in base units, so the type names no other: a `Float[km]` would hold metres.
    fn float_ty(&mut self, e: &ast::Expr, args: &[ast::Arg]) -> R<Ty> {
        let [arg] = args else {
            return Err(IrError::error("E-TYPE-ARITY", e.span, "`Float[..]` takes one unit: `Float[m/s]`"));
        };
        let unit = self.unit(&arg.value)?;
        if unit.factor != Ratio::ONE {
            let base = dim_text(&unit.dim);
            let what = format!("a quantity counts in base units, here `{base}`");
            return Err(IrError::error("E-UNIT-MISMATCH", arg.value.span, what).with_edit(arg.value.span, base));
        }
        Ok(Ty::qty(Ty::Float, unit.dim))
    }

    /// `Decimal[2]`, `Money[USD]`.
    fn decimal_ty(&mut self, e: &ast::Expr, base: &ast::Expr, args: &[ast::Arg]) -> R<Ty> {
        let arg = match args {
            [arg] if arg.name.is_none() => &arg.value,
            _ => {
                let what = "`Decimal[..]` takes how many digits it keeps, `Money[..]` a currency";
                return Err(IrError::error("E-TYPE-ARITY", e.span, what));
            }
        };
        match (base.as_name(), &arg.kind) {
            (Some("Money"), AK::Name(code)) => match Currency::named(code) {
                Some(currency) => Ok(Ty::qty(Ty::Decimal(Scale::Currency), currency.into())),
                None => Err(IrError::error("E-NAME-UNKNOWN", arg.span, format!("no currency `{code}`"))),
            },
            (Some("Decimal"), AK::Num(n)) => match super::expr::parse_int(n).and_then(|n| u32::try_from(n).ok()) {
                Some(n) if n <= MOST_DIGITS => Ok(Ty::Decimal(Scale::Digits(n))),
                _ => {
                    let what = format!("a Decimal keeps 0 to {MOST_DIGITS} digits after the point");
                    Err(IrError::error("E-CLAIM", arg.span, what))
                }
            },
            _ => Err(IrError::unsupported(e.span, format!("the type `{}`", self.prog.snippet(e.span)))),
        }
    }

    /// `of` takes `takes` type arguments and got `given`.
    pub(crate) fn type_arity(&self, takes: usize, given: usize, of: &ast::Expr, span: Span) -> R<()> {
        if takes == given {
            return Ok(());
        }
        let what = format!("`{}` takes {takes} type argument(s)", self.prog.snippet(of.span));
        Err(IrError::error("E-TYPE-ARITY", span, what))
    }

    /// What is written for the type parameters `generics` of `of`: types, and numbers for those that are an `Int`.
    pub(crate) fn type_args(
        &mut self,
        m: ModuleId,
        generics: &[Generic],
        args: &[ast::Arg],
        of: &ast::Expr,
        span: Span,
    ) -> R<Vec<TyArg>> {
        self.type_arity(generics.len(), args.len(), of, span)?;
        let one = |(g, a): (&Generic, &ast::Arg)| match g.bound {
            Bound::Int => Ok(TyArg::Size(self.const_size(m, &a.value)?)),
            _ => Ok(TyArg::Ty(self.lower_ty(m, &a.value)?)),
        };
        generics.iter().zip(args).map(one).collect()
    }

    /// `Array[u64, 2]`: a size below the type's own bounds, or left open by a value parameter.
    fn array_ty(&mut self, m: ModuleId, e: &ast::Expr, args: &[ast::Arg]) -> R<Ty> {
        let [item, size] = args else {
            let what = "`Array[..]` takes what it holds and how many: `Array[u8, 16]`";
            return Err(IrError::error("E-TYPE-ARITY", e.span, what));
        };
        let (item, n) = (self.lower_ty(m, &item.value)?, self.const_size(m, &size.value)?);
        match n.known() {
            Some(..0) => Err(IrError::error("E-CLAIM", size.span, "an array holds none or more, never fewer")),
            Some(n) if n > MOST_ITEMS => {
                Err(IrError::unsupported(size.span, format!("an array of more than {MOST_ITEMS} items")))
            }
            _ => Ok(Ty::Array(Box::new(item), n)),
        }
    }

    /// `Atomic[u32]`: what a machine reads and writes in one step.
    fn atomic_ty(&mut self, m: ModuleId, e: &ast::Expr, args: &[ast::Arg]) -> R<Ty> {
        let [of] = args else {
            return Err(IrError::error("E-TYPE-ARITY", e.span, "`Atomic[..]` takes what it holds: `Atomic[u32]`"));
        };
        match self.lower_ty(m, &of.value)? {
            t @ (Ty::Word(_) | Ty::Bool) => Ok(Ty::Atomic(Box::new(t))),
            _ => {
                let what = "a machine changes no such value in one step";
                Err(IrError::error("E-TYPE-MISMATCH", of.span, what)
                    .with_expected("a sized integer or `Bool`", self.prog.snippet(of.span)))
            }
        }
    }

    /// The type called `e`, which takes no type arguments.
    pub(super) fn is_declared(&self, m: ModuleId, e: &ast::Expr) -> bool {
        self.binding_of(&Cx::new(m, BodyKind::Value), e).is_some()
    }

    /// What `Id[..]` is an id of: a type parameter, a declared type, or a name that no type has.
    fn brand(&mut self, m: ModuleId, e: &ast::Expr) -> R<Brand> {
        if let Some(i) = e.as_name().and_then(|n| self.generics.iter().position(|g| g.name == n)) {
            self.record(e.span, NameTarget::Local(self.generics[i].span));
            return Ok(Brand::Param(next_id(i)));
        }
        let kind = || {
            let text = self.prog.snippet(e.span);
            IrError::error("E-NAME-KIND", e.span, format!("`{text}` names nothing that has ids"))
                .with_expected("the name of a type, or a new one: `Id[User]`", text)
        };
        match (self.binding_of(&Cx::new(m, BodyKind::Value), e), e.as_name()) {
            (Some(Ok(Binding::Decl(DeclRef::Type(t)))), _) => Ok(Brand::Type(t)),
            (Some(Err(d)), _) => Err(d),
            (None, Some(n)) if n.starts_with(char::is_uppercase) && !is_built_in(n) => Ok(Brand::Name(n.to_string())),
            _ => Err(kind()),
        }
    }

    fn whole_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        let ty = self.named_ty(m, e)?;
        if let Ty::Named(t, _) = &ty {
            self.type_arity(self.prog.ty(*t).generics.len(), 0, e, e.span)?;
        }
        Ok(ty)
    }

    /// The type called `e`, without type arguments.
    fn named_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        let cx = Cx::new(m, BodyKind::Value);
        match self.binding_of(&cx, e) {
            Some(Ok(Binding::Decl(DeclRef::Type(t)))) => Ok(Ty::Named(t, Vec::new())),
            Some(Ok(_)) => {
                Err(IrError::error("E-NAME-KIND", e.span, format!("`{}` is not a type", self.prog.snippet(e.span))))
            }
            Some(Err(d)) => Err(d),
            None => match e.as_name() {
                Some("Time") => Ok(Ty::Time),
                Some("Float") => Ok(Ty::Float),
                Some("Bytes") => Ok(Ty::Bytes),
                Some("Token") => Ok(Ty::Token),
                Some("Date") => Ok(Ty::Date),
                Some("Url") => Ok(Ty::Url),
                Some("Regex") => Ok(Ty::Regex),
                Some("Decimal") => Ok(Ty::Decimal(Scale::Exact)),
                Some(n) if let Some(word) = Word::named(n) => Ok(Ty::Word(word)),
                Some(n) => {
                    Err(self.without_arguments(m, n, e.span).unwrap_or_else(|| self.unknown_name(&cx, n, e.span)))
                }
                None => Err(IrError::unsupported(e.span, "this type")),
            },
        }
    }
}

impl Lowerer {
    /// `List` or `Trace` alone: a type of the language that has to say of what it is.
    fn without_arguments(&self, m: ModuleId, name: &str, at: Span) -> Option<IrError> {
        let wrong = |form: &str| IrError::error("E-TYPE-ARITY", at, format!("`{name}` says of what it is: `{form}`"));
        Some(match name {
            "List" | "Set" | "Option" => wrong(&format!("{name}[Int]")),
            "Map" => wrong("Map[Text, Int]"),
            "Id" => wrong("Id[Account]"),
            // Of a law about whatever the module does, all of its rules.
            "Trace" => {
                let rules = self.prog.rules.iter().map(|r| &r.info).filter(|r| r.module == m);
                let rules: Vec<&str> = rules.map(|r| r.name.as_str()).collect();
                match rules.as_slice() {
                    [] => wrong("Trace[buy]").with_note("a trace is made of calls of rules, and this module has none"),
                    rules => {
                        let form = format!("Trace[{}]", rules.join(" | "));
                        wrong(&form)
                            .with_edit(at, form.clone())
                            .with_note("a trace is any sequence of calls of these rules")
                    }
                }
            }
            _ => return None,
        })
    }
}

fn is_built_in(name: &str) -> bool {
    CoreHead::named(name).is_some() || matches!(name, "Bool" | "Option" | "Result" | "Trace" | "Money")
}

/// A literal and the type it bounds: a whole number, a length of time in nanoseconds, an amount of money, a quantity in
/// base units, or a number with a part of a whole, which bounds a `Float`.
fn bound_of(n: &Num) -> Option<(Ty, Ratio)> {
    let base = match &n.suffix {
        Suffix::None if n.whole().is_ok() => Ty::Int,
        Suffix::None | Suffix::Percent => Ty::Float,
        Suffix::Time(_) => {
            n.whole().ok()?;
            Ty::Time
        }
        Suffix::Money(currency) => {
            n.ratio().ok()?.exactly(currency.digits()).ok()?;
            Ty::qty(Ty::Decimal(Scale::Currency), (*currency).into())
        }
        Suffix::Unit(unit) => Ty::qty(Ty::Float, unit.dim.clone()),
        Suffix::Bytes(_) => {
            n.whole().ok()?;
            Ty::Int
        }
        Suffix::Word(_) => return None,
    };
    Some((base, n.ratio().ok()?))
}

/// What languages call the value that is not there.
fn is_nothing(name: &str) -> bool {
    name == "none" || name_elsewhere(name).is_some_and(|row| row.word == Some("none"))
}
