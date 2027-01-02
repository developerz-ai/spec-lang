//! Lowering type expressions.

use super::Lowerer;
use super::core::CORE;
use super::cx::{BodyKind, Cx, R};
use super::decl::flatten_bar;
use super::pattern::no_item_names;
use super::reserved::{REPLICATED, reserved};
use super::scope::Binding;
use crate::core::CoreHead;
use crate::error::IrError;
use crate::expr::{ExprKind, UnOp};
use crate::ids::*;
use crate::names::NameTarget;
use crate::num::{Currency, Num, Ratio, Suffix, Word};
use crate::program::{DeclInfo, TypeDef};
use crate::ty::{Bound, Brand, Claim, ClaimUse, Generic, MOST_ITEMS, RangeTy, Scale, Size, Ty, TyArg, dim_text};
use spec_lang_diag::name_elsewhere;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};
use spec_lang_syntax::{FileId, Span};

/// More digits after the point than this leave no room before it: `10^38` is the last power of ten in 128 bits.
const MOST_DIGITS: u32 = 38;

/// Whether a number of a type can be written so: literals, constants, and arithmetic on them. `1..=top()` is none.
fn is_number(e: &ast::Expr) -> bool {
    match &e.kind {
        AK::Num(_) | AK::Name(_) | AK::Field(..) => true,
        AK::Unary(UnOp::Neg | UnOp::Pos, x) | AK::Sup(x, _) => is_number(x),
        AK::Index(x, _) => is_number(x),
        AK::Binary(_, l, r) => is_number(l) && is_number(r),
        AK::Group { args, .. } => matches!(args.as_slice(), [one] if is_number(&one.value)),
        // `BLOCK.div(8, ceil)`.
        AK::Call(callee, _) => matches!(&callee.kind, AK::Field(of, _) if is_number(of)),
        _ => false,
    }
}

/// `"in progress"` as `InProgress`; `None` where it holds no words.
fn variant_of(text: &str) -> Option<String> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_');
    if !text.starts_with(|c: char| c.is_ascii_alphabetic()) || !text.chars().all(is_plain) {
        return None;
    }
    let words = text.split([' ', '-', '_']).filter(|w| !w.is_empty());
    Some(words.map(|w| w[..1].to_uppercase() + &w[1..]).collect())
}

impl Lowerer {
    /// The type that `e` writes. In a signature, where it is wrong: that is told, and a type that nobody knows stands for
    /// it.
    pub(crate) fn lower_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        let got = self.written_ty(m, e);
        self.or_unknown(got)
    }

    pub(crate) fn or_unknown(&mut self, got: R<Ty>) -> R<Ty> {
        match (&self.signs, got) {
            (Some(name), Err(d)) if !self.core => {
                if !self.is_of_unknown(&d) {
                    self.errors.push(d.in_decl(name));
                    self.unknown += 1;
                }
                Ok(self.unknown_ty())
            }
            (_, got) => got,
        }
    }

    /// Whether `d` speaks of a type that is told to be wrong where it is declared.
    fn is_of_unknown(&self, d: &IrError) -> bool {
        let to = d.span.and_then(|at| self.names.borrow().get(&(at.file, at.lo)).map(|n| n.to));
        let Some(NameTarget::Decl(DeclRef::Type(t))) = to else { return false };
        matches!(&self.prog.ty(t).def, TypeDef::Alias(Ty::Named(of, _)) if self.prog.unknown_type == Some(*of))
    }

    pub(in crate::lower) fn unknown_ty(&mut self) -> Ty {
        let id = self.prog.unknown_type.unwrap_or_else(|| {
            let nowhere = Span::new(FileId(u32::MAX), 0, 0);
            let info = DeclInfo::new(CORE, "_", nowhere, nowhere);
            let DeclRef::Type(id) = self.declare_type(info) else { return self.prog.option_type };
            id
        });
        self.prog.unknown_type = Some(id);
        Ty::Named(id, Vec::new())
    }

    fn written_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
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
        if let AK::Name(_) = &e.kind
            && self.is_type(m, e)
        {
            return self.whole_ty(m, e);
        }
        if let AK::Index(base, args) = &e.kind
            && self.is_type(m, base)
        {
            return self.applied_ty(m, e, base, args);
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
            AK::Index(base, _) if base.as_name() == Some("Int") => Err(IrError::error(
                "E-TYPE-MISMATCH",
                e.span,
                "an `Int` counts and has no unit: a quantity is a `Float`",
            )
            .with_edit(base.span, "Float")),
            AK::Index(base, args) if base.as_name() == Some(REPLICATED) && !self.is_type(m, base) => {
                let d = reserved(e.span, "a state with copies in several places", "in 1.0 a state is one place");
                Err(match args.as_slice() {
                    [of, ..] => d.with_edit(e.span, self.prog.snippet(of.value.span)),
                    [] => d,
                })
            }
            AK::Index(base, args) if matches!(base.as_name(), Some("Decimal" | "Money")) => {
                self.decimal_ty(e, base, args)
            }
            AK::Index(base, args) if base.as_name() == Some("Text") => self.sized_ty(m, e, Ty::Text, args),
            AK::Index(base, args) if base.as_name() == Some("Bytes") => self.sized_ty(m, e, Ty::Bytes, args),
            AK::Index(base, args) => {
                let name = base.as_name().unwrap_or("");
                if name == "Trace" {
                    return Err(no_trace(e.span).with_note(
                        "a `law` is asked of every order of calls: `law holds(t: Trace[add | remove]) = t.states.all(w => ..);`",
                    ));
                }
                if name == "Id" {
                    let [ast::Arg { name: None, value, .. }] = args.as_slice() else {
                        return Err(IrError::error("E-TYPE-ARITY", e.span, "`Id[...]` takes what it is an id of"));
                    };
                    return Ok(Ty::Id(self.brand(m, value)?));
                }
                by_position(name, args)?;
                match name {
                    "Array" => return self.array_ty(m, e, args),
                    "Atomic" => return self.atomic_ty(m, e, args),
                    _ => {}
                }
                if CoreHead::named(name).is_none() && name != "Option" {
                    return self.applied_ty(m, e, base, args);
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
                    // Any other head was taken before.
                    _ => Err(self.no_type(e)),
                }
            }
            AK::Arrow(..) if !(self.core || self.functions) => {
                let what = "a function is no data: it is an argument or the result of a `fn`";
                Err(IrError::error("E-TYPE-MISMATCH", e.span, what).with_note(
                    "name the choices, `type Rule = Even | Above(n: Int);`, and say in a `fn` what each does",
                ))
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
                if let Some(end) = [lo, hi].into_iter().find(|x| !is_number(x)) {
                    let what = "an end of a range type is a number, a constant, or computed from such";
                    let text = |x: &ast::Expr| self.prog.snippet(x.span);
                    let below = if *op == AB::RangeIncl { "<=" } else { "<" };
                    let claim = format!("Int where self >= {} and self {below} {}", text(lo), text(hi));
                    return Err(IrError::error("E-TYPE-MISMATCH", end.span, what)
                        .with_edit(e.span, claim)
                        .with_note("what is only known when it runs is a claim: `where`"));
                }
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
                Err(self.no_type(e).with_edit(e.span, format!("List[{of}]")).with_note("a list of them is `List[Int]`"))
            }
            AK::Binary(AB::Bar, ..) => {
                let mut alts = Vec::new();
                flatten_bar(e, &mut alts);
                Err(self.no_union(m, e.span, &alts, false))
            }
            _ => Err(self.no_type(e)),
        }
    }

    fn no_type(&self, e: &ast::Expr) -> IrError {
        IrError::error("E-TYPE-MISMATCH", e.span, format!("`{}` is no type", self.prog.snippet(e.span)))
    }

    /// `Small | Big` of two types, `"small" | "large"`, `1..=3 | 7..=9`: between the `|` of a `type` stand its variants.
    /// `in_type` when they are all of a `type`, which can have such variants instead.
    pub(super) fn no_union(&self, m: ModuleId, span: Span, alts: &[&ast::Expr], in_type: bool) -> IrError {
        let d = IrError::error(
            "E-TYPE-UNION",
            span,
            "a type is no union of values or of other types: `|` stands between variants",
        );
        let all = |of: &dyn Fn(&ast::Expr) -> Option<String>, between: &str| {
            alts.iter().map(|a| of(a)).collect::<Option<Vec<_>>>().map(|parts| parts.join(between))
        };
        let text = |a: &ast::Expr| self.prog.snippet(a.span).to_string();
        let range = |a: &ast::Expr| {
            let is_range = matches!(a.kind, AK::Binary(AB::RangeIncl | AB::RangeExcl, ..));
            match a.kind {
                AK::Num(_) => Some(format!("self == {}", text(a))),
                _ if is_range => Some(format!("self in {}", text(a))),
                _ => None,
            }
        };
        if let Some(claim) = all(&range, " or ") {
            return d.with_edit(span, format!("Int where {claim}"));
        }
        // `Text | none` of TypeScript and Python.
        if let [a, b] = alts {
            let missing = |x: &ast::Expr| x.as_name().is_some_and(is_nothing);
            if let Some((of, none)) = if missing(b) { Some((a, b)) } else { missing(a).then_some((b, a)) } {
                return IrError::error("E-NAME-KIND", none.span, "a value that may be missing has a type of its own")
                    .with_edit(span, format!("Option[{}]", text(of)))
                    .with_note("`Option[T]` is `Some(v)` or `none`");
            }
        }
        if !in_type {
            return d.with_note("declare what it is, a `type` with a variant for each, and write its name here");
        }
        let is_free = |name: &str| self.scopes.lookup(m, name).is_err();
        let word = |a: &ast::Expr| match &a.kind {
            AK::Text(t) if t.prefix.is_none() => variant_of(&t.raw).filter(|name| is_free(name)),
            _ => None,
        };
        if let Some(variants) = all(&word, " | ") {
            return d.with_edit(span, variants).with_note("a variant is a name, and nobody misspells it unseen");
        }
        let holds = |a: &ast::Expr| {
            let name = match &a.kind {
                AK::Name(n) => n.clone(),
                AK::Index(of, _) => of.as_name()?.to_string(),
                _ => return None,
            };
            let name = format!("Of{name}");
            is_free(&name).then(|| format!("{name}(value: {})", text(a)))
        };
        match all(&holds, " | ") {
            Some(sum) => {
                d.with_edit(span, sum).with_note("a variant holds a value of each type, and a `match` tells them apart")
            }
            None => d,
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
        let no_bound = || {
            let what = format!("`{}` is no end of a range", self.prog.snippet(e.span));
            IrError::error("E-TYPE-MISMATCH", e.span, what)
        };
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
            _ => Err(self.no_type(e)),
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
                Err(IrError::error("E-CLAIM", size.span, format!("an array holds at most {MOST_ITEMS} items")))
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

    /// `Page[Int]`, of a type of the program.
    fn applied_ty(&mut self, m: ModuleId, e: &ast::Expr, base: &ast::Expr, args: &[ast::Arg]) -> R<Ty> {
        by_position(base.as_name().unwrap_or(""), args)?;
        match self.named_ty(m, base)? {
            // A name for the type before it, an alias, takes arguments like any other.
            Ty::Named(t, _) => {
                let generics = self.prog.ty(t).generics.clone();
                Ok(Ty::Named(t, self.type_args(m, &generics, args, base, e.span)?))
            }
            _ => {
                let name = self.prog.snippet(base.span);
                let d = IrError::error("E-TYPE-ARITY", e.span, format!("`{name}` takes no type arguments"));
                Err(d.with_edit(e.span, name))
            }
        }
    }

    /// Whether `e` names a type of the program, which goes before one of the language: no core name is reserved. Where it
    /// names another thing too, that is an error, told by who reads the type.
    pub(super) fn is_type(&self, m: ModuleId, e: &ast::Expr) -> bool {
        match &e.kind {
            AK::Name(n) => {
                let is = self.scopes.has_type(self.home(m, e.span), n);
                if !is {
                    self.record_language(m, n, e.span);
                }
                is
            }
            _ => {
                let named = self.binding_of(&Cx::new(m, BodyKind::Value), e);
                matches!(named, Some(Ok(Binding::Decl(DeclRef::Type(_)))))
            }
        }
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

    /// The type called `e`, which takes no type arguments.
    fn whole_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        let ty = self.named_ty(m, e)?;
        if let Ty::Named(t, _) = &ty {
            self.type_arity(self.prog.ty(*t).generics.len(), 0, e, e.span)?;
        }
        Ok(ty)
    }

    /// The type called `e`, without type arguments.
    fn named_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Ty> {
        // A variant, a constant or a handler of the name is no type, so it does not hide this one.
        if !self.is_type(m, e)
            && let Some(ty) = e.as_name().and_then(core_type)
        {
            return Ok(ty);
        }
        let cx = Cx::new(m, BodyKind::Value);
        match (self.binding_of(&cx, e), e.as_name()) {
            (Some(Ok(Binding::Decl(DeclRef::Type(t)))), _) => Ok(Ty::Named(t, Vec::new())),
            (Some(Err(d)), _) => Err(d),
            (Some(_), _) => {
                Err(IrError::error("E-NAME-KIND", e.span, format!("`{}` is not a type", self.prog.snippet(e.span))))
            }
            (None, Some(n)) => {
                Err(self.without_arguments(m, n, e.span).unwrap_or_else(|| self.unknown_name(&cx, n, e.span)))
            }
            (None, None) => Err(self.own_module(&cx, e.span).unwrap_or_else(|| self.no_type(e))),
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

/// A `Trace[..]` that is no parameter of a `law` or a `fn`. Nobody draws one there, and nobody could give one.
pub(super) fn no_trace(at: Span) -> IrError {
    let what = "a trace is the type of a parameter of a `law`, or of a `fn` that a law calls, and of nothing else";
    IrError::error("E-TYPE-MISMATCH", at, what)
}

/// The type of the language called `name` that takes no arguments, beside `Int`, `Bool` and `Text`.
fn core_type(name: &str) -> Option<Ty> {
    Some(match name {
        "Time" => Ty::Time,
        "Float" => Ty::Float,
        "Bytes" => Ty::Bytes,
        "Token" => Ty::Token,
        "Date" => Ty::Date,
        "Url" => Ty::Url,
        "Regex" => Ty::Regex,
        "Decimal" => Ty::Decimal(Scale::Exact),
        _ => Ty::Word(Word::named(name)?),
    })
}

/// No argument of a type has a name.
fn by_position(name: &str, args: &[ast::Arg]) -> R<()> {
    let Some(n) = args.iter().find_map(|a| a.name.as_ref()) else { return Ok(()) };
    let what = format!("the arguments of `{name}` have no names: `{name}[...]` takes them by position");
    Err(IrError::error("E-TYPE-ARITY", n.span, what))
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
pub(super) fn is_nothing(name: &str) -> bool {
    name == "none" || name_elsewhere(name).is_some_and(|row| row.word == Some("none"))
}
