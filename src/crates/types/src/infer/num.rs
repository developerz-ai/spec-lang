//! Numbers: what a literal is, and what the operators give.
//!
//! **Limits.** `Int` and `Time` are the numbers a program can write; every other one is refused before it gets here.

use super::Body;
use super::say::{Why, in_text, symbol};
use crate::ty::Type;
use spec_lang_diag::Diag;
use spec_lang_ir::num::{Dim, Suffix};
use spec_lang_ir::{BinOp, Expr, ExprKind};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// `-x`, `+x`.
    #[inline(never)]
    pub(super) fn signed(&mut self, x: &'p Expr) -> Type {
        self.number(x, Why::Operand(BinOp::Sub))
    }

    /// `x` where a number belongs: an `Int` or a `Time`, whichever it is.
    #[inline(never)]
    pub(super) fn number(&mut self, x: &'p Expr, why: Why<'p>) -> Type {
        let t = self.synth(x);
        let t = self.held(t);
        match self.known(&t) {
            Type::Var(_) => {
                self.unify(&t, &Type::int());
                Type::int()
            }
            t @ (Type::Int(_) | Type::Time | Type::Error) => t,
            other => self.mismatch(x, &Type::int(), &other, why),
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
        let t = self.synth(l);
        let t = self.held(t);
        let t = match self.known(&t) {
            // Of the types with operators only `Int` has any but `+` and `-`.
            Type::Var(_) if !matches!(op, BinOp::Add | BinOp::Sub) => {
                self.unify(&t, &Type::int());
                self.check(r, &Type::int(), Why::Operand(op));
                Type::int()
            }
            // `x => x + 1`: the other side may say it.
            Type::Var(_) => {
                let other = self.synth(r);
                let other = self.held(other);
                self.unify(&t, &other);
                match self.known(&other) {
                    Type::Error => return Type::Error,
                    Type::Var(_) => return self.ambiguous(l.span, format!("`{}`", symbol(op))),
                    other => other,
                }
            }
            Type::Error => {
                self.synth(r);
                return Type::Error;
            }
            known if op == BinOp::Add && known == Type::Text => {
                self.synth(r);
                self.blame(l);
                return self.joined(l, r, span);
            }
            Type::Int(_) if op == BinOp::Mul => return self.scaled(l, r),
            Type::Time if op == BinOp::Mul => {
                if self.check(r, &Type::int(), Why::Operand(op)) == Type::Error {
                    self.blame(l);
                    return Type::Error;
                }
                return Type::Time;
            }
            Type::Time if op == BinOp::Div => return self.time_by(l, r, span),
            known if !applies(op, &known) => {
                self.synth(r);
                return self.no_operator(op, l, &known);
            }
            known => {
                if self.check(r, &known, Why::Operand(op)) == Type::Error {
                    self.blame(l);
                    return Type::Error;
                }
                known
            }
        };
        if !applies(op, &t) {
            return self.no_operator(op, l, &t);
        }
        if op == BinOp::Div {
            return self.which_quotient(span);
        }
        t
    }

    /// `n * x`: what an `Int` times a number is.
    #[inline(never)]
    fn scaled(&mut self, l: &'p Expr, r: &'p Expr) -> Type {
        let t = self.number(r, Why::Operand(BinOp::Mul));
        if t == Type::Error {
            self.blame(l);
        }
        t
    }

    /// `t / u`: how many times one `Time` goes into another. By an `Int` it has a rest.
    #[inline(never)]
    fn time_by(&mut self, l: &'p Expr, r: &'p Expr, span: Span) -> Type {
        match self.number(r, Why::Operand(BinOp::Div)) {
            Type::Time => Type::Float(Dim::NONE),
            Type::Error => {
                self.blame(l);
                Type::Error
            }
            _ => {
                self.wrong(
                    Diag::error("E-OPEN", span, "a Time by an Int is an open choice: say how to round")
                        .with_alternative("rounds down", Vec::new())
                        .with_alternative("truncates toward zero", Vec::new())
                        .with_note("write `t.div(n * 1ns, floor) * 1ns`, or another rounding"),
                );
                Type::Time
            }
        }
    }

    #[inline(never)]
    fn no_operator(&mut self, op: BinOp, l: &'p Expr, t: &Type) -> Type {
        self.blame(l);
        let text = self.text(t);
        let numbers = Diag::error("E-TYPE-MISMATCH", l.span, format!("`{}` does not apply to {text}", symbol(op)));
        let takes = match op {
            BinOp::Add => "an Int, a Time, a List or a Set",
            BinOp::Sub => "an Int, a Time or a Set",
            BinOp::Mul | BinOp::Div => "an Int or a Time",
            _ => "an Int",
        };
        self.wrong(numbers.with_expected(takes, text))
    }

    /// `a + b` of two texts. A literal goes into the new text as it is written.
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
        let text = part(l).zip(part(r)).map(|(a, b)| format!("\"{a}{b}\""));
        let mut d = Diag::error("E-TYPE-MISMATCH", span, "`+` does not join Text").with_note("write \"{a}{b}\"");
        if let Some(text) = text {
            d = d.with_edit(span, text);
        }
        self.wrong(d)
    }

    /// `a / b` of two `Int`: the quotient has a rest, and only the author knows where it goes.
    #[inline(never)]
    fn which_quotient(&mut self, span: Span) -> Type {
        self.wrong(
            Diag::error("E-OPEN", span, "`/` on Int is an open choice: say how to round")
                .with_alternative("rounds down", Vec::new())
                .with_alternative("truncates toward zero", Vec::new())
                .with_note("write `a.div(b, floor)` or `a.div(b, trunc)`"),
        );
        Type::int()
    }
}

/// What a literal with a suffix is; `None` of one that no program writes yet.
pub(super) fn literal(suffix: &Suffix) -> Option<Type> {
    matches!(suffix, Suffix::Time(_)).then_some(Type::Time)
}

/// Whether `op` takes two values of `t`.
fn applies(op: BinOp, t: &Type) -> bool {
    match t {
        Type::Int(_) | Type::Error => true,
        Type::Time => matches!(op, BinOp::Add | BinOp::Sub),
        Type::List(_) => op == BinOp::Add,
        Type::Set(_) => matches!(op, BinOp::Add | BinOp::Sub),
        _ => false,
    }
}
