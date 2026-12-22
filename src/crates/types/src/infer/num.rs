//! Numbers: what a literal is, and what the operators give.
//!
//! **Limits.** `Int` is the only number a program can write so far; every other one is refused before it gets here.

use super::Body;
use super::say::{Why, in_text, symbol};
use crate::ty::Type;
use spec_lang_diag::Diag;
use spec_lang_ir::{BinOp, Expr, ExprKind};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// `-x`, `+x`.
    #[inline(never)]
    pub(super) fn signed(&mut self, x: &'p Expr) -> Type {
        self.check(x, &Type::int(), Why::Operand(BinOp::Sub));
        Type::int()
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

    #[inline(never)]
    fn no_operator(&mut self, op: BinOp, l: &'p Expr, t: &Type) -> Type {
        self.blame(l);
        let text = self.text(t);
        let numbers = Diag::error("E-TYPE-MISMATCH", l.span, format!("`{}` does not apply to {text}", symbol(op)));
        let takes = match op {
            BinOp::Add => "an Int, a List or a Set",
            BinOp::Sub => "an Int or a Set",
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

/// Whether `op` takes two values of `t`.
fn applies(op: BinOp, t: &Type) -> bool {
    match t {
        Type::Int(_) | Type::Error => true,
        Type::List(_) => op == BinOp::Add,
        Type::Set(_) => matches!(op, BinOp::Add | BinOp::Sub),
        _ => false,
    }
}
