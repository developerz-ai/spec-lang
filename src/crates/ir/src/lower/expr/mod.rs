//! Lowering expressions: which function lowers each form.

pub(super) mod call;
mod cond;
mod device;
mod free;
mod lambda;
mod literal;
mod live;
mod name;

pub(crate) use free::FREE_NAMES;

pub(crate) use literal::parse_int;

pub(crate) use live::looped;

use super::Lowerer;
use super::cx::{BodyKind, Cx, R};
use super::scope::Binding;
use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::name::Name;
use crate::program::{TypeDef, Variant};
use spec_lang_diag::Edit;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK, UnOp as AU};

impl Lowerer {
    pub(crate) fn lower_expr(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        let mark = cx.mark();
        let out = self.lower_condition(cx, e);
        cx.pop_to(mark);
        out
    }

    /// An expression that decides what comes next. The names its `.is(..)` bind stay in scope: they have a value
    /// wherever it holds, and the caller ends them behind what it decides.
    pub(crate) fn lower_condition(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        let is = self.condition(cx, e);
        self.or(is, Some(e.span), || Expr::wrong(e.span))
    }

    fn condition(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        let span = e.span;
        let kind = match &e.kind {
            AK::Name(n) => return self.lower_name(cx, n, span),
            AK::Num(s) => self.lower_number(s, span)?,
            AK::Bool(b) => ExprKind::Bool(*b),
            AK::Text(t) => return self.lower_text(cx, t),
            AK::Hole(i) => ExprKind::Hole { name: i.name.clone(), ty: None },
            AK::Group { args, trailing_comma } => {
                if args.is_empty() {
                    ExprKind::Unit
                } else if args.iter().any(|a| a.name.is_some()) {
                    return Err(self.no_group_of_names(cx, args, span));
                } else if args.len() == 1 && !trailing_comma {
                    return self.lower_condition(cx, &args[0].value);
                } else {
                    ExprKind::Tuple(self.lower_positional(cx, args)?)
                }
            }
            AK::List(args) => ExprKind::List(self.lower_positional(cx, args)?),
            AK::Field(recv, name) => {
                if let Some(effect) = self.effect_of(cx, recv, name, false, span)? {
                    return Ok(Expr::new(ExprKind::EffectRead(effect), span));
                }
                if let Some(b) = self.binding_of(cx, e) {
                    return self.lower_binding(cx, b?, &name.name, span);
                }
                if name.name == "values"
                    && let Some(Ok(Binding::Decl(DeclRef::Type(t)))) = self.binding_of(cx, recv)
                    && let TypeDef::Sum(variants) = &self.prog.ty(t).def
                {
                    return self.every_variant(t, variants, span);
                }
                if let Some((world, state)) = self.state_in_world(recv, name) {
                    return Ok(Expr::new(
                        ExprKind::Prop { recv: Box::new(self.lower_expr(cx, world)?), name: Name::new(&state) },
                        span,
                    ));
                }
                if let Some(of_device) = self.device_field(cx, e)? {
                    return Ok(of_device);
                }
                ExprKind::Prop { recv: Box::new(self.lower_expr(cx, recv)?), name: Name::new(&name.name) }
            }
            AK::Call(callee, args) => return self.lower_call(cx, callee, args, span),
            AK::Index(recv, args) => {
                let arg = self.one_key(cx, recv, args, span)?;
                if let Some(quantity) = self.lower_quantity(recv, &arg.value, span)? {
                    return Ok(Expr::new(quantity, span));
                }
                ExprKind::Index {
                    recv: Box::new(self.lower_expr(cx, recv)?),
                    key: Box::new(self.lower_expr(cx, &arg.value)?),
                }
            }
            AK::Unary(op, x) => match op {
                AU::Neg | AU::Pos | AU::Not => ExprKind::Unary(*op, Box::new(self.lower_expr(cx, x)?)),
                AU::Own | AU::Ref | AU::Mut => return Err(not_lent(*op, span)),
            },
            AK::Binary(AB::And, l, r) => {
                let l = Box::new(self.lower_condition(cx, l)?);
                ExprKind::Binary(BinOp::And, l, Box::new(self.lower_condition(cx, r)?))
            }
            AK::Binary(AB::Implies, l, r) => {
                let mark = cx.mark();
                let l = self.lower_condition(cx, l)?;
                let r = self.lower_expr(cx, r);
                cx.pop_to(mark);
                let at = l.span;
                let l = if cx.body == BodyKind::Law { Expr::new(ExprKind::Premise(Box::new(l)), at) } else { l };
                ExprKind::Binary(BinOp::Implies, Box::new(l), Box::new(r?))
            }
            AK::Binary(op, l, r) => {
                let bop = match op {
                    AB::Add => BinOp::Add,
                    AB::Sub => BinOp::Sub,
                    AB::Mul => BinOp::Mul,
                    AB::Div => BinOp::Div,
                    AB::Mod => BinOp::Mod,
                    AB::Pow => BinOp::Pow,
                    AB::Band => BinOp::Band,
                    AB::Bor => BinOp::Bor,
                    AB::Bxor => BinOp::Bxor,
                    AB::Shl => BinOp::Shl,
                    AB::Shr => BinOp::Shr,
                    AB::Or => BinOp::Or,
                    // Above: names go from their left side to their right.
                    AB::And | AB::Implies => return Err(IrError::unsupported(span, "this operator")),
                    AB::RangeIncl | AB::RangeExcl => {
                        let lo = Box::new(self.lower_expr(cx, l)?);
                        let hi = Box::new(self.lower_expr(cx, r)?);
                        return Ok(Expr::new(ExprKind::Range { lo, hi, inclusive: *op == AB::RangeIncl }, span));
                    }
                    AB::Bar => {
                        let between = Span { lo: l.span.hi, hi: r.span.lo, ..span };
                        let edit = |word: &str| vec![Edit { span: between, text: format!(" {word} ") }];
                        return Err(IrError::error(
                            "E-TYPE-MISMATCH",
                            span,
                            "`|` stands between variants, patterns and rules",
                        )
                        .with_alternative("of two conditions: either of them", edit("or"))
                        .with_alternative("of two numbers: the bits of both", edit("bor")));
                    }
                    AB::Where => {
                        let what = "`where` narrows a type, as in `Int where self > 0`, and this is a value";
                        return Err(IrError::error("E-TYPE-MISMATCH", span, what));
                    }
                    AB::PlusMinus => {
                        let x = Box::new(self.lower_expr(cx, l)?);
                        let by = Box::new(self.lower_expr(cx, r)?);
                        return Ok(Expr::new(ExprKind::Around { x, by }, span));
                    }
                };
                ExprKind::Binary(bop, Box::new(self.lower_expr(cx, l)?), Box::new(self.lower_expr(cx, r)?))
            }
            AK::Sup(x, n) => ExprKind::Binary(
                BinOp::Pow,
                Box::new(self.lower_expr(cx, x)?),
                Box::new(Expr::new(ExprKind::Int(i128::from(*n)), span)),
            ),
            AK::Compare(first, rest) => self.lower_compare(cx, first, rest)?,
            AK::Lambda(params, body) => ExprKind::Lambda(self.lower_lambda(cx, params, body, span)?),
            AK::Arrow(from, to) => {
                let d = IrError::error("E-TYPE-MISMATCH", span, "`a -> b` is no value").with_note(
                    "it stands in a step of a test, in `@cases`, in `@given` and in `Map(...)`; two values are `(a, b)`, and a small function is `x => x + 1`",
                );
                let arrow = Span { lo: from.span.hi, hi: to.span.lo, ..span };
                return Err(if from.as_name().is_some() { d.with_edit(arrow, " => ") } else { d });
            }
            AK::Else(v, f) => self.lower_else(cx, v, f)?,
            AK::Cond(c, a, b) => self.lower_cond(cx, c, a, b)?,
            AK::Fail(x) => ExprKind::Fail(self.lower_failure(cx, x)?),
        };
        Ok(Expr::new(kind, span))
    }

    /// `Seat.values`: every value of a sum whose variants have no data, in the order they are declared.
    fn every_variant(&self, ty: TypeId, variants: &[Variant], span: Span) -> R<Expr> {
        if let Some(v) = variants.iter().find(|v| !v.fields.is_empty()) {
            let name = &self.prog.ty(ty).info.name;
            let what = format!("`{name}` has no `values`: `{}` holds data, so it is many values", v.name);
            return Err(IrError::error("E-NAME-KIND", span, what));
        }
        let one = |tag| Expr::new(ExprKind::Variant { ty, tag: next_id(tag) }, span);
        Ok(Expr::new(ExprKind::List((0..variants.len()).map(one).collect()), span))
    }

    /// An argument of a call: a value, or a place that is lent for as long as the call runs, `mut x`, `ref x`.
    pub(crate) fn lower_arg(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        let (mutable, of) = match &e.kind {
            AK::Unary(AU::Mut, of) => (true, of),
            AK::Unary(AU::Ref, of) => (false, of),
            _ => return self.lower_expr(cx, e),
        };
        let place = if mutable { self.lower_place(cx, of)? } else { self.lower_read(cx, of)? };
        Ok(Expr::new(ExprKind::Borrow { mutable, place }, e.span))
    }

    pub(crate) fn lower_positional(&mut self, cx: &mut Cx, args: &[ast::Arg]) -> R<Vec<Expr>> {
        let mut out = Vec::new();
        for a in args {
            if let Some(n) = &a.name {
                return Err(IrError::error("E-TYPE-ARITY", n.span, format!("`{}:` names no parameter here", n.name)));
            }
            out.push(self.lower_expr(cx, &a.value)?);
        }
        Ok(out)
    }

    /// `(x: 1, y: 2)`: a value whose parts have names is of a type that is declared.
    fn no_group_of_names(&self, cx: &Cx, args: &[ast::Arg], span: Span) -> IrError {
        let given: Vec<&str> = args.iter().filter_map(|a| Some(a.name.as_ref()?.name.as_str())).collect();
        let d = IrError::error("E-TYPE-ARITY", span, "a group in parentheses has no names");
        let is_it = |t: TypeId| {
            let fields = self.sigs.get(&Callee::Record(t)).filter(|_| self.prog.ty(t).info.module == cx.module);
            fields.is_some_and(|f| f.len() == given.len() && f.iter().all(|(name, _)| given.contains(&name.as_str())))
        };
        let mut found = (0..self.prog.types.len()).map(|i| TypeId(next_id(i))).filter(|t| is_it(*t));
        if let (Some(t), None) = (found.next(), found.next()) {
            let name = self.prog.ty(t).info.name.clone();
            return d.with_edit(Span { hi: span.lo, ..span }, &name).with_note(format!("`{name}` has these fields"));
        }
        let fields = given.iter().map(|n| format!("{n}: ..")).collect::<Vec<_>>().join(", ");
        d.with_note(format!(
            "declare a record, `type Name({fields});`, and write `Name(..)`; a tuple has no names: `(1, 2)`"
        ))
    }

    /// The one key between the brackets of `recv[..]`.
    pub(crate) fn one_key<'a>(&self, cx: &Cx, recv: &ast::Expr, args: &'a [ast::Arg], span: Span) -> R<&'a ast::Arg> {
        let wrong = |what: &str| IrError::error("E-TYPE-ARITY", span, what);
        match args {
            [one] => {
                let Some(from) = &one.name else { return Ok(one) };
                // `xs[a:b]` of another language.
                let text = |x: &ast::Expr| {
                    let text = self.prog.snippet(x.span);
                    if matches!(x.kind, AK::Name(_) | AK::Num(_)) { text.to_string() } else { format!("({text})") }
                };
                let (from, to) = (&from.name, text(&one.value));
                let of = self.prog.snippet(recv.span);
                Err(wrong("a key has no name, and a part of a list is no index")
                    .with_edit(span, format!("{of}.drop({from}).take({to} - {from})"))
                    .with_note("a part is what is left out and how many are taken"))
            }
            [] => Err(wrong("nothing stands between the brackets: an index takes one key")),
            [first, .., last] => {
                let all = first.span.to(last.span);
                let d = wrong("an index takes one key");
                // `pair[Int, Text]`: type arguments, of a function that nobody calls here.
                let is_code =
                    matches!(self.binding_of(cx, recv), Some(Ok(Binding::Decl(DeclRef::Fn(_) | DeclRef::Type(_)))));
                Err(if is_code || args.iter().any(|a| a.name.is_some()) {
                    d
                } else {
                    d.with_edit(all, format!("({})", self.prog.snippet(all)))
                        .with_note("the key of a `Map[(Int, Int), T]` is one tuple: `grid[(1, 2)]`")
                })
            }
        }
    }

    /// `fail "not found"`: an error is a name that a caller can ask for.
    fn no_error_name(&self, x: &ast::Expr) -> IrError {
        let d =
            IrError::error("E-GUARD-FORM", x.span, "behind `fail` stands the name of an error, with data or without")
                .with_expected("`fail NotFound` or `fail Taken(by)`", self.prog.snippet(x.span));
        let AK::Text(t) = &x.kind else { return d };
        let words = t.raw.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
        let name: String = words.map(|w| w[..1].to_uppercase() + &w[1..]).collect();
        let is_name = name.starts_with(|c: char| c.is_ascii_uppercase()) && name.len() <= 40;
        if is_name { d.with_edit(x.span, name) } else { d }
    }

    /// `fail Name` or `fail Name(data)`. The name of a record type is that type, and its fields are the parameters.
    pub(crate) fn lower_failure(&mut self, cx: &mut Cx, x: &ast::Expr) -> R<Failure> {
        let (word, args) = match &x.kind {
            AK::Call(c, args) => (&**c, args.as_slice()),
            _ => (x, &[][..]),
        };
        let error = self.error_at(cx, word).unwrap_or_else(|| Err(self.no_error_name(x)))?;
        let args = match error.ty {
            Some(t) => self.bind_args(cx, Callee::Record(t), args, x.span)?,
            None => Args::positional(self.lower_positional(cx, args)?),
        };
        Ok(Failure { error, args })
    }

    /// The error that `word` names, by itself or behind its module: `Held`, `base.Held`.
    pub(crate) fn error_at(&self, cx: &Cx, word: &ast::Expr) -> Option<R<ErrorRef>> {
        let name = match &word.kind {
            AK::Name(name) => return Some(self.error_named(cx, name, word.span)),
            AK::Field(_, name) => name.name.clone(),
            _ => return None,
        };
        match self.binding_of(cx, word)? {
            Ok(Binding::Decl(DeclRef::Type(t))) if self.sigs.contains_key(&Callee::Record(t)) => {
                Some(Ok(ErrorRef { name, ty: Some(t), span: word.span }))
            }
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        }
    }

    /// The error called `name`: a record type of that name declares its data.
    fn error_named(&self, cx: &Cx, name: &str, span: Span) -> R<ErrorRef> {
        let ty = match self.lookup(cx.module, name, span) {
            Ok(Binding::Decl(DeclRef::Type(t))) if self.sigs.contains_key(&Callee::Record(t)) => {
                self.resolve(cx, name, span).map_err(|why| self.unresolved(cx, name, span, why))?;
                Some(t)
            }
            _ => None,
        };
        Ok(ErrorRef { name: name.to_string(), ty, span })
    }
}

/// `own x`, `ref x` or `mut x` where nothing is lent.
fn not_lent(op: AU, span: Span) -> IrError {
    match op {
        AU::Own => IrError::error("E-ALTITUDE", span, "a value is not made owned where it is used")
            .with_note("it is owned from the `return` of a rule that gives `-> own T`"),
        _ => IrError::error("E-PLACE-ESCAPE", span, "a place is lent to a call only, for as long as it runs")
            .with_note("as an argument: `clear(mut used, 3);`"),
    }
}
