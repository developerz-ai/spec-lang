//! Numbers: what a literal is, and what the operators give.
//!
//! A number without a suffix is what its place says ([`Literal`]): beside a `Float` it is one. A `Decimal` keeps its
//! digits, and what `*` and `/` give is exact until it is rounded.
//!
//! A word has one width, and wraps: `u8` and `u16` meet only through `x.int`.

use super::Body;
use super::say::{Why, in_text, receiver, symbol};
use crate::dim;
use crate::solve::Literal;
use crate::ty::Type;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::num::{ArithError, Dim, Num, Ratio, Suffix};
use spec_lang_ir::{BinOp, DeclInfo, Expr, ExprKind, Scale, UnOp};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// The type of `0.5`, `90s`, `19.99USD` or `70%`; `None` of one that no program writes yet.
    pub(super) fn literal(&mut self, n: &'p Num, span: Span) -> Option<Type> {
        let part = Literal::Fraction;
        let t = match &n.suffix {
            Suffix::Time(_) => return Some(Type::Time),
            Suffix::None => self.it.solver.number(if n.whole().is_ok() { Literal::Whole } else { part }),
            Suffix::Percent => self.it.solver.number(part),
            // `0.005USD` is no price, but may stand beside an amount nobody has rounded.
            Suffix::Money(currency) => {
                let rest = n.ratio().and_then(|x| x.exactly(currency.digits()));
                let kept = rest != Err(ArithError::Inexact);
                Type::Decimal(if kept { Scale::Currency } else { Scale::Exact }, Dim::from(*currency))
            }
            Suffix::Unit(unit) => Type::Float(unit.dim.clone()),
            Suffix::Word(word) => Type::Word(*word),
            Suffix::Bytes(_) => return None,
        };
        let float = n.float().is_ok();
        self.it.written.push(Written { value: n.ratio().ok(), float, ty: t.clone(), span, decl: self.decl });
        Some(t)
    }

    /// `5`.
    pub(super) fn whole_literal(&mut self, n: i128, span: Span) -> Type {
        let t = self.it.solver.number(Literal::Whole);
        self.it.written.push(Written { value: Some(n.into()), float: true, ty: t.clone(), span, decl: self.decl });
        t
    }

    /// `-x`, `+x`.
    #[inline(never)]
    pub(super) fn signed(&mut self, op: UnOp, x: &'p Expr) -> Type {
        let before = self.it.written.len();
        let t = self.number(x, Why::Operand(BinOp::Sub));
        // `-128i8`: the number is the one with its sign. A length of time is none that is written down.
        if let (UnOp::Neg, ExprKind::Int(_) | ExprKind::Num(_)) = (op, &x.kind)
            && let Some(last) = self.it.written.get_mut(before..).and_then(<[Written]>::last_mut)
        {
            last.value = last.value.and_then(|x| Ratio::ZERO.sub(x).ok());
        }
        t
    }

    /// `x` where a number of items or of bits belongs: an `Int`, or a word of any width.
    pub(super) fn count(&mut self, x: &'p Expr, why: Why<'p>) -> Type {
        let t = self.synth(x);
        match self.known(&t) {
            Type::Word(word) => Type::Word(word),
            found if self.unify(&t, &Type::int()) => found,
            found => self.mismatch(x, &Type::int(), &found, why),
        }
    }

    /// `x` where a number belongs, whichever it is.
    #[inline(never)]
    pub(super) fn number(&mut self, x: &'p Expr, why: Why<'p>) -> Type {
        let t = self.synth(x);
        let t = self.held(t);
        if self.it.solver.is_open_number(&t) {
            return t;
        }
        match self.known(&t) {
            Type::Var(_) => {
                self.unify(&t, &Type::int());
                Type::int()
            }
            t if is_number(&t) || t == Type::Error => t,
            other => self.mismatch(x, &Type::int(), &other, why),
        }
    }

    /// `x` beside an `a`, as in `a + x` and `a < x`: a value of the same type, or a decimal of the same unit with other
    /// digits. Gives its own type.
    #[inline(never)]
    pub(super) fn beside(&mut self, x: &'p Expr, a: &Type, why: Why<'p>) -> Type {
        let Type::Decimal(_, unit) = self.it.solver.shallow(a).clone() else { return self.check(x, a, why) };
        let t = self.synth(x);
        let t = self.held(t);
        if self.unify(&t, a) {
            return a.clone();
        }
        match self.known(&t) {
            Type::Error => Type::Error,
            Type::Decimal(scale, other) if other == unit => Type::Decimal(scale, other),
            other => self.mismatch(x, a, &other, why),
        }
    }

    #[inline(never)]
    pub(super) fn binary(&mut self, op: BinOp, l: &'p Expr, r: &'p Expr, span: Span) -> Type {
        if let BinOp::And | BinOp::Or | BinOp::Implies = op {
            let sides = |b: &mut Self| {
                for side in [l, r] {
                    b.check(side, &Type::Bool, Why::Logic(symbol(op)));
                }
            };
            // What an `and` binds, whoever it decides for has too.
            if op == BinOp::And {
                sides(self)
            } else {
                self.scope(sides)
            }
            return Type::Bool;
        }
        let goes_on = op == BinOp::Add && matches!(l.kind, ExprKind::Binary(BinOp::Add, ..));
        if goes_on {
            self.sums.push((r, span));
        }
        let t = self.synth(l);
        if goes_on {
            self.sums.pop();
        }
        let t = self.held(t);
        if self.it.solver.is_open_number(&t) {
            return self.after_literal(op, l, &t, r, span);
        }
        match self.known(&t) {
            // Of the types with operators only `Int` has any but `+` and `-`.
            Type::Var(_) if !matches!(op, BinOp::Add | BinOp::Sub) => {
                self.unify(&t, &Type::int());
                self.arithmetic(op, l, &Type::int(), r, span)
            }
            // `x => x + 1`: the other side may say it.
            Type::Var(_) => {
                let other = self.synth(r);
                let other = self.held(other);
                self.unify(&t, &other);
                if self.it.solver.is_open_number(&other) {
                    return other;
                }
                match self.known(&other) {
                    Type::Error => Type::Error,
                    Type::Var(_) => self.ambiguous(l.span, format!("`{}`", symbol(op))),
                    other if applies(op, &other) => other,
                    other => self.no_operator(op, l, &other),
                }
            }
            Type::Error => {
                self.synth(r);
                Type::Error
            }
            Type::Text if op == BinOp::Add => {
                self.synth(r);
                self.blame(l);
                self.joined(l, r, span)
            }
            known if is_number(&known) => self.arithmetic(op, l, &known, r, span),
            Type::Date if matches!(op, BinOp::Add | BinOp::Sub) => self.days(op, r),
            known if !applies(op, &known) => {
                self.synth(r);
                self.no_operator(op, l, &known)
            }
            known => {
                if self.check(r, &known, Why::Operand(op)) == Type::Error {
                    self.blame(l);
                    return Type::Error;
                }
                known
            }
        }
    }

    /// `due + 3`, `due - 3`, `late - due`: a date and a number of days, or the days between two.
    #[inline(never)]
    fn days(&mut self, op: BinOp, r: &'p Expr) -> Type {
        let t = self.synth(r);
        let t = self.held(t);
        let is_open = self.it.solver.is_open_number(&t) || op == BinOp::Add && matches!(self.known(&t), Type::Var(_));
        if is_open && self.unify(&t, &Type::int()) {
            return Type::Date;
        }
        match self.known(&t) {
            Type::Error => Type::Error,
            Type::Int(unit) if unit.is_none() => Type::Date,
            Type::Date if op == BinOp::Sub => Type::int(),
            Type::Var(_) => self.ambiguous(r.span, format!("`{}`", symbol(op))),
            other => {
                self.blame(r);
                let takes = if op == BinOp::Add { "an Int, of days" } else { "an Int, of days, or a Date" };
                let text = self.text(&other);
                let what = format!("`{}` does not take Date and {text} together", symbol(op));
                let d = Diag::error("E-TYPE-MISMATCH", r.span, what).with_expected(takes, text);
                self.wrong(if other == Type::Time { self.no_length(d, op, r) } else { d })
            }
        }
    }

    /// `due + 3d`: with the days that the literal `r` is, or how to say them of another length of time.
    fn no_length(&self, d: Diag, op: BinOp, r: &Expr) -> Diag {
        const DAY: i128 = 86_400_000_000_000;
        let d = d.with_note("a date has no hours, and `1d` is 24 of them: what is added is a number of days, an Int");
        let length = if let ExprKind::Num(n) = &r.kind { n.whole().ok() } else { None };
        match length {
            Some(n) if n % DAY == 0 => d.with_edit(r.span, (n / DAY).to_string()),
            Some(_) => d,
            None => {
                let length = self.p.snippet(r.span);
                let is_name = length.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
                let (op, length) = (symbol(op), if is_name { length.to_string() } else { format!("({length})") });
                d.with_note(format!("the whole days in it: `{op} {length}.div(1d, floor)`"))
            }
        }
    }

    /// `2 op r`: `t`, the type of the literal `l`, may be what `r` is.
    #[inline(never)]
    fn after_literal(&mut self, op: BinOp, l: &'p Expr, t: &Type, r: &'p Expr, span: Span) -> Type {
        if matches!(op, BinOp::Pow | BinOp::Shl | BinOp::Shr) {
            let known = self.known(t);
            return self.arithmetic(op, l, &known, r, span);
        }
        let other = self.synth(r);
        let other = self.held(other);
        let both = self.it.solver.is_open_number(&other);
        match op {
            BinOp::Add | BinOp::Sub if both => {
                self.unify(t, &other);
                t.clone()
            }
            // What they give has more digits than they have: it is no `Decimal[2]`, even where both could be.
            _ if both && self.either_has_a_part(t, &other) => {
                let exact = self.it.solver.number(Literal::Exact);
                self.unify(t, &other);
                self.unify(t, &exact);
                exact
            }
            BinOp::Mul | BinOp::Div => {
                let right = self.known(&other);
                match right {
                    Type::Float(_) => self.unify(t, &Type::Float(Dim::NONE)),
                    Type::Word(_) => self.unify(t, &right),
                    _ => true,
                };
                let left = self.known(t);
                self.combined(op, l, &left, r, &right, span)
            }
            _ => match self.known(&other) {
                Type::Error => Type::Error,
                Type::Var(_) => {
                    self.unify(t, &other);
                    t.clone()
                }
                right if self.unify(t, &right) => {
                    if applies(op, &right) {
                        right
                    } else {
                        self.no_operator(op, r, &right)
                    }
                }
                right if is_number(&right) => {
                    let left = self.known(t);
                    self.mismatch(l, &right, &left, Why::Operand(op))
                }
                right => {
                    let left = self.known(t);
                    self.mismatch(r, &left, &right, Why::Operand(op))
                }
            },
        }
    }

    fn either_has_a_part(&mut self, a: &Type, b: &Type) -> bool {
        let int = Type::int();
        !self.it.solver.could(a, &int) || !self.it.solver.could(b, &int)
    }

    /// `l op r`, `l` being the number `a`.
    #[inline(never)]
    fn arithmetic(&mut self, op: BinOp, l: &'p Expr, a: &Type, r: &'p Expr, span: Span) -> Type {
        // `n + "1"` lacks a number, `n + " cups"` makes a text.
        let is_text = |x: &Expr| match &x.kind {
            ExprKind::Text(text) => text.trim().parse::<f64>().is_err(),
            other => matches!(other, ExprKind::Interp(_)),
        };
        if op == BinOp::Add && is_text(r) {
            self.synth(r);
            return self.joined(l, r, span);
        }
        let why = Why::Operand(op);
        let b = match op {
            BinOp::Add | BinOp::Sub => self.beside(r, a, why),
            BinOp::Mul | BinOp::Div => {
                let t = self.number(r, why);
                match a {
                    Type::Float(_) => self.unify(&t, &Type::Float(Dim::NONE)),
                    Type::Word(_) => self.unify(&t, a),
                    _ => true,
                };
                t
            }
            BinOp::Pow => self.check(r, &Type::int(), why),
            BinOp::Shl | BinOp::Shr if applies(op, a) => {
                return if self.count(r, Why::Shift) == Type::Error { Type::Error } else { a.clone() };
            }
            _ if applies(op, a) => self.check(r, a, why),
            _ => {
                self.synth(r);
                return self.no_operator(op, l, a);
            }
        };
        let b = self.known(&b);
        self.combined(op, l, a, r, &b, span)
    }

    /// What `l op r` gives, of an `a` and a `b`.
    #[inline(never)]
    fn combined(&mut self, op: BinOp, l: &'p Expr, a: &Type, r: &'p Expr, b: &Type, span: Span) -> Type {
        if *b == Type::Error {
            self.blame(l);
            return Type::Error;
        }
        let given = match op {
            BinOp::Mul => dim::product(a, b),
            BinOp::Div if matches!((a, b), (Type::Int(_) | Type::Time, Type::Int(_))) || matches!(a, Type::Word(_)) => {
                return self.which_quotient(l, a, r, span);
            }
            BinOp::Div => dim::quotient(a, b),
            BinOp::Pow => match dim::power(a, whole(r)) {
                Some(t) => Some(t),
                None => return self.no_operator(op, l, a),
            },
            _ => dim::sum(a, b),
        };
        given.unwrap_or_else(|| self.not_together(op, a, r, b))
    }

    /// `l op r` of two numbers that `op` does not take together.
    #[inline(never)]
    fn not_together(&mut self, op: BinOp, a: &Type, r: &'p Expr, b: &Type) -> Type {
        self.blame(r);
        if matches!(b, Type::Var(_)) {
            return self.ambiguous(r.span, format!("`{}`", symbol(op)));
        }
        let takes = match (op, a) {
            (BinOp::Mul, Type::Time) => "Int".to_string(),
            (BinOp::Mul, Type::Decimal(..)) => "an Int, a Decimal or a rate".to_string(),
            (BinOp::Mul, Type::Int(_)) => "a number or a Time".to_string(),
            (_, Type::Float(_)) => "a Float or a Time".to_string(),
            (_, Type::Decimal(_, unit)) if !unit.is_none() => format!("an Int, a Decimal or {}", self.text(a)),
            (_, Type::Decimal(..)) => "an Int or a Decimal".to_string(),
            _ => self.text(a),
        };
        let (a, b) = (self.text(a), self.text(b));
        let what = format!("`{}` does not take {a} and {b} together", symbol(op));
        self.wrong(Diag::error("E-TYPE-MISMATCH", r.span, what).with_expected(takes, b))
    }

    #[inline(never)]
    fn no_operator(&mut self, op: BinOp, l: &'p Expr, t: &Type) -> Type {
        self.blame(l);
        let text = self.text(t);
        let numbers = Diag::error("E-TYPE-MISMATCH", l.span, format!("`{}` does not apply to {text}", symbol(op)));
        let takes = match op {
            BinOp::Add => "a number, a Time, a Date, a List, a Set or Bytes",
            BinOp::Sub => "a number, a Time, a Date or a Set",
            BinOp::Mul | BinOp::Div => "a number or a Time",
            _ => "an Int",
        };
        let d = numbers.with_expected(takes, text);
        self.wrong(if let Type::Option(_) = t { d.with_note(self.none_there(l)) } else { d })
    }

    /// `e` is a `found` where a `want` belongs, both numbers of one kind: what stands between them is a unit, or
    /// digits that somebody has to round away.
    pub(super) fn differ(&self, e: &Expr, want: &Type, found: &Type) -> Option<Diag> {
        let (want, found) = (self.it.solver.known(want), self.it.solver.known(found));
        let (u, v) = match (&want, &found) {
            (Type::Int(u), Type::Int(v))
            | (Type::Float(u), Type::Float(v))
            | (Type::Decimal(_, u), Type::Decimal(_, v)) => (u, v),
            _ => return None,
        };
        let texts = |d: Diag| d.with_expected(want.text(self.p), found.text(self.p));
        if u != v {
            return Some(texts(Diag::error("E-UNIT-MISMATCH", e.span, "these two do not have one unit")));
        }
        let (Type::Decimal(s, _), Type::Decimal(t, _)) = (&want, &found) else { return None };
        let keeps = s.digits(u)?;
        if t.digits(v).is_some_and(|n| n <= keeps) {
            return None;
        }
        let src = self.p.snippet(e.span);
        if let ExprKind::Num(_) = e.kind {
            let what = format!("`{src}` is no {}: that has {keeps} digits after the point", want.text(self.p));
            return Some(Diag::error("E-UNIT-ROUND", e.span, what));
        }
        let whole = match &e.kind {
            ExprKind::Binary(..) | ExprKind::Unary(..) | ExprKind::Else { .. } | ExprKind::If { .. } => {
                format!("({src})")
            }
            _ => src.to_string(),
        };
        let what = format!("this may have more than {keeps} digits after the point, and nobody says how to round");
        let edit = format!("{whole}.round(half_even)");
        Some(texts(Diag::error("E-UNIT-ROUND", e.span, what)).with_edit(e.span, edit))
    }

    /// `a + b` where one is a text, with what is added to it in the same breath: `n + " of " + m` is one text. A literal
    /// goes into the new one as it is written.
    #[inline(never)]
    fn joined(&mut self, l: &Expr, r: &Expr, span: Span) -> Type {
        let part = |x: &Expr| {
            let src = self.p.snippet(x.span);
            match &x.kind {
                ExprKind::Text(_) | ExprKind::Interp(_) => {
                    src.strip_prefix('"').and_then(|s| s.strip_suffix('"')).map(str::to_string)
                }
                _ => in_text(src),
            }
        };
        // A sum around this one begins where it does; one in the argument of a call does not.
        let around = self.sums.iter().rev().take_while(|(_, sum)| sum.lo == span.lo);
        let (added, sums): (Vec<&Expr>, Vec<Span>) = around.copied().unzip();
        let span = sums.last().copied().unwrap_or(span);
        let parts: Option<String> = [l, r].into_iter().chain(added).map(part).collect();
        let text = parts.map(|parts| format!("\"{parts}\""));
        let mut d = Diag::error("E-TYPE-MISMATCH", span, "`+` does not join Text").with_note("write \"{a}{b}\"");
        if let Some(text) = text {
            d = d.with_edit(span, text);
        }
        self.wrong(d)
    }

    /// `a / b` where the quotient is whole: it has a rest, and only the author knows where it goes.
    #[inline(never)]
    fn which_quotient(&mut self, l: &Expr, a: &Type, r: &Expr, span: Span) -> Type {
        let (what, write) = match a {
            Type::Time => ("a Time by an Int", "write `t.div(n * 1ns, floor) * 1ns`, or another rounding"),
            Type::Word(_) => ("`/` on a machine word", "write `a.div(b, floor)` or `a.div(b, trunc)`"),
            _ => ("`/` on Int", "write `a.div(b, floor)` or `a.div(b, trunc)`"),
        };
        let of = |x: &Expr| receiver(x, self.p.snippet(x.span));
        let quotient = |mode: &str| match a {
            Type::Time => format!("{}.div({} * 1ns, {mode}) * 1ns", of(l), of(r)),
            _ => format!("{}.div({}, {mode})", of(l), self.p.snippet(r.span)),
        };
        let edit = |mode| vec![Edit { span, text: quotient(mode) }];
        let d = Diag::error("E-OPEN", span, format!("{what} is an open choice: say how to round"))
            .with_alternative("rounds down", edit("floor"))
            .with_alternative("truncates toward zero", edit("trunc"))
            .with_note(write);
        self.wrong(d);
        a.clone()
    }
}

/// A number as written, and what its place made of it.
pub(super) struct Written<'p> {
    /// `None` past 128 bits.
    pub value: Option<Ratio>,
    /// Whether a `Float` reaches as far.
    pub float: bool,
    pub ty: Type,
    pub span: Span,
    pub decl: &'p DeclInfo,
}

impl Written<'_> {
    /// What is wrong when a value of its type cannot be this number: no digit is dropped unasked.
    pub(super) fn mistake(&self, p: &spec_lang_ir::Program) -> Option<Diag> {
        let src = p.snippet(self.span);
        let beyond = |what| Some(Diag::error("E-CLAIM", self.span, format!("the number `{src}` is {what}")));
        let value = match (&self.ty, self.value) {
            (Type::Float(_), _) => return if self.float { None } else { beyond("past the greatest Float") },
            (Type::Error, _) => return None,
            (_, Some(value)) => value,
            (_, None) => return beyond("more than 128 bits hold"),
        };
        let (code, what) = match &self.ty {
            Type::Decimal(scale, unit) => {
                let keeps = scale.digits(unit)?;
                match value.exactly(keeps) {
                    Ok(_) => return None,
                    Err(ArithError::Inexact) => (
                        "E-UNIT-ROUND",
                        format!("`{src}` is no {}: that has {keeps} digits after the point", self.ty.text(p)),
                    ),
                    Err(_) => return beyond("more than 128 bits hold"),
                }
            }
            Type::Word(word) => {
                let word = *word;
                let (least, most) = (word.min(), word.max());
                if (Ratio::from(least)..=Ratio::from(most)).contains(&value) {
                    return None;
                }
                ("E-CLAIM", format!("{} is no {}: those go from {least} to {most}", value.text(None), word.name()))
            }
            _ => return None,
        };
        Some(Diag::error(code, self.span, what).with_decl(p.qualified(self.decl)))
    }
}

/// `2`, where an exponent has to be known: a unit takes part in it.
fn whole(e: &Expr) -> Option<i128> {
    if let ExprKind::Int(n) = e.kind { Some(n) } else { None }
}

pub(super) fn is_number(t: &Type) -> bool {
    matches!(t, Type::Int(_) | Type::Word(_) | Type::Decimal(..) | Type::Float(_) | Type::Time)
}

/// Whether `op` takes two values of `t`.
fn applies(op: BinOp, t: &Type) -> bool {
    match (op, t) {
        (_, Type::Error) => true,
        (BinOp::Add, Type::List(_) | Type::Bytes) => true,
        (BinOp::Add | BinOp::Sub, Type::Set(_)) => true,
        (BinOp::Add | BinOp::Sub, t) => is_number(t),
        (_, Type::Int(unit)) => unit.is_none(),
        (_, Type::Word(_)) => true,
        _ => false,
    }
}
