//! Numbers a type needs while the program is read: the end of `0..<FRAMES`, the `n` of `Array[T, n]`, `@size(4KiB)`.
//!
//! A literal, a constant, a value parameter of the declaration, and arithmetic on them. Nothing says of a constant
//! that types use it, and none has to be written before it is used. Its own text is read, not what it is evaluated to:
//! types are lowered before any body. What only running can tell, a call of a `fn` above all, is a mistake here.

use super::Lowerer;
use super::cx::{BodyKind, Cx, R};
use super::cycle::Cycle;
use super::decl::body_expr;
use super::scope::Binding;
use crate::error::IrError;
use crate::expr::UnOp;
use crate::ids::*;
use crate::names::NameTarget;
use crate::num::{ArithError, Num, Rounding, Suffix};
use crate::program::TypeDef;
use crate::ty::{Bound, Size, SizeOp};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};

impl Lowerer {
    /// The whole number `e` is, as far as the value parameters of the declaration leave it known.
    pub(crate) fn const_size(&self, m: ModuleId, e: &ast::Expr) -> R<Size> {
        Reader { lw: self, way: Vec::new() }.size(m, e)
    }

    /// The whole number `e` is.
    pub(crate) fn const_int(&self, m: ModuleId, e: &ast::Expr) -> R<i128> {
        match self.const_size(m, e)? {
            Size::Is(n) => Ok(n),
            Size::Param(_) | Size::Op(..) => {
                let what = "this number is known when the program is read, and a value parameter only where it is used";
                Err(IrError::error("E-TYPE-MISMATCH", e.span, what)
                    .with_note("a value parameter is the size of an `Array`, or an argument of another type"))
            }
        }
    }

    /// `f` of the module and the text of what `e` stands for: of the value of a constant, for its name, and of `e`
    /// itself where it is no constant.
    pub(crate) fn const_text<T>(
        &self,
        m: ModuleId,
        e: &ast::Expr,
        f: impl FnOnce(ModuleId, &ast::Expr) -> R<T>,
    ) -> R<T> {
        let mut reader = Reader { lw: self, way: Vec::new() };
        let (mut m, mut e) = (m, e);
        while let Some((c, value)) = reader.constant(m, e)? {
            reader.way.push(c);
            (m, e) = (self.prog.constant(c).info.module, value);
        }
        f(m, e)
    }
}

/// What reads one number.
struct Reader<'l> {
    lw: &'l Lowerer,
    /// The constants on the way to what is being read: one that comes again needs itself.
    way: Vec<ConstId>,
}

impl<'l> Reader<'l> {
    fn size(&mut self, m: ModuleId, e: &ast::Expr) -> R<Size> {
        match &e.kind {
            AK::Num(s) => match Num::parse(s) {
                Ok(n) if matches!(n.suffix, Suffix::None | Suffix::Bytes(_)) => {
                    n.whole().map(Size::Is).map_err(|why| no_value(&why, e.span))
                }
                _ => Err(IrError::error(
                    "E-TYPE-MISMATCH",
                    e.span,
                    format!("`{s}` is no whole number, and a type computes only with these"),
                )
                .with_expected("a whole number", s.clone())),
            },
            AK::Group { args, trailing_comma: false } if args.len() == 1 && args[0].name.is_none() => {
                self.size(m, &args[0].value)
            }
            AK::Unary(UnOp::Pos, x) => self.size(m, x),
            AK::Unary(UnOp::Neg, x) => {
                let x = self.size(m, x)?;
                compute(SizeOp::Sub, Size::Is(0), x, e.span)
            }
            AK::Sup(x, n) => {
                let x = self.size(m, x)?;
                compute(SizeOp::Pow, x, Size::Is(i128::from(*n)), e.span)
            }
            AK::Binary(op, l, r) => {
                let op = match op {
                    AB::Add => SizeOp::Add,
                    AB::Sub => SizeOp::Sub,
                    AB::Mul => SizeOp::Mul,
                    AB::Mod => SizeOp::Mod,
                    AB::Pow => SizeOp::Pow,
                    AB::Shl => SizeOp::Shl,
                    _ => return Err(not_read(e.span)),
                };
                let (l, r) = (self.size(m, l)?, self.size(m, r)?);
                compute(op, l, r, e.span)
            }
            AK::Call(callee, args) => self.member(m, callee, args, e.span),
            AK::Name(_) | AK::Field(..) => self.named(m, e),
            _ => Err(not_read(e.span)),
        }
    }

    /// `a.div(b, ceil)`, `a.min(b)`, `a.max(b)`.
    fn member(&mut self, m: ModuleId, callee: &ast::Expr, args: &[ast::Arg], span: Span) -> R<Size> {
        let AK::Field(of, name) = &callee.kind else { return Err(not_read(span)) };
        if args.iter().any(|a| a.name.is_some()) {
            return Err(not_read(span));
        }
        let (op, b) = match (name.name.as_str(), args) {
            ("div", [b, mode]) => (SizeOp::Div(self.rounding(&mode.value)?), b),
            ("min", [b]) => (SizeOp::Min, b),
            ("max", [b]) => (SizeOp::Max, b),
            _ => return Err(not_read(span)),
        };
        let (a, b) = (self.size(m, of)?, self.size(m, &b.value)?);
        compute(op, a, b, span)
    }

    fn rounding(&self, word: &ast::Expr) -> R<Rounding> {
        let prog = &self.lw.prog;
        let modes = prog.types.get(prog.core.ids.rounding.index()).map(|t| &t.def);
        let Some(TypeDef::Sum(modes)) = modes else { return Err(not_read(word.span)) };
        let tag = modes.iter().position(|v| word.as_name() == Some(v.name.as_str()));
        tag.and_then(|tag| Rounding::of_tag(next_id(tag))).ok_or_else(|| {
            let known: Vec<&str> = modes.iter().map(|v| v.name.as_str()).collect();
            IrError::error("E-NAME-UNKNOWN", word.span, "no such way to round")
                .with_expected(format!("one of {}", known.join(", ")), self.lw.prog.snippet(word.span))
        })
    }

    fn named(&mut self, m: ModuleId, e: &ast::Expr) -> R<Size> {
        // The text of a constant stands in no declaration that has parameters.
        if let AK::Name(n) = &e.kind
            && let Some(i) = self.lw.generics.iter().position(|g| g.name == *n && self.way.is_empty())
        {
            self.lw.record(e.span, NameTarget::Local(self.lw.generics[i].span));
            return match self.lw.generics[i].bound {
                Bound::Int => Ok(Size::Param(next_id(i))),
                _ => Err(IrError::error("E-NAME-KIND", e.span, format!("`{n}` is a type, not a number"))),
            };
        }
        let Some((c, value)) = self.constant(m, e)? else {
            return match e.as_name() {
                Some(n) => Err(self.lw.unknown_name(&Cx::new(m, BodyKind::Value), n, e.span)),
                None => Err(not_read(e.span)),
            };
        };
        self.way.push(c);
        let n = self.size(self.lw.prog.constant(c).info.module, value).map_err(|why| {
            // Of the text the type does not show, say who asked.
            if why.code == "E-DECL-CYCLE" { why } else { why.with_note(self.asked(e)) }
        });
        self.way.pop();
        n
    }

    fn asked(&self, e: &ast::Expr) -> String {
        let prog = &self.lw.prog;
        format!("the type at {} needs this number", prog.location(e.span))
    }

    /// The constant `e` names, and the expression it is; `None` where `e` names none.
    fn constant(&self, m: ModuleId, e: &ast::Expr) -> R<Option<(ConstId, &'l ast::Expr)>> {
        let prog = &self.lw.prog;
        let c = match self.lw.binding_of(&Cx::new(m, BodyKind::Value), e) {
            None => return Ok(None),
            Some(b) => match b? {
                Binding::Decl(DeclRef::Const(c)) => c,
                _ => {
                    let what = format!("`{}` is no constant", prog.snippet(e.span));
                    return Err(IrError::error("E-NAME-KIND", e.span, what)
                        .with_note("a type needs a number that is known when the program is read"));
                }
            },
        };
        let round = self.way.iter().position(|on| *on == c).map_or(&[][..], |from| &self.way[from..]);
        if let Some(cycle) = Cycle::of(round.iter().copied().map(DeclRef::Const)) {
            return Err(cycle.error(prog, "a type needs its number before anything runs"));
        }
        match prog.ast_of(DeclRef::Const(c)).and_then(body_expr) {
            Some(value) => Ok(Some((c, value))),
            None => Err(not_read(e.span)),
        }
    }
}

/// `a op b`, or what cannot be known until the parameters are.
fn compute(op: SizeOp, a: Size, b: Size, span: Span) -> R<Size> {
    match (a.known(), b.known()) {
        (Some(x), Some(y)) => op.apply(x, y).map(Size::Is).map_err(|why| no_value(&why, span)),
        _ => Ok(Size::op(op, a, b)),
    }
}

fn no_value(why: &ArithError, span: Span) -> IrError {
    let what = match why {
        ArithError::DivByZero => "it divides by zero",
        ArithError::TooLarge => "it is beyond 128 bits",
        ArithError::Inexact | ArithError::NotFinite => "it is not whole",
    };
    IrError::error("E-CLAIM", span, format!("a type needs this number, and {what}"))
}

fn not_read(span: Span) -> IrError {
    let what = "a number in a type is a literal, a constant, or arithmetic on them";
    IrError::error("E-TYPE-MISMATCH", span, what)
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use crate::ty::Ty;
    use crate::{DeclRef, TypeDef, load_sources};

    /// The two ends of the range `T`.
    fn ends(text: &str) -> (i128, i128) {
        let sources = vec![("m".to_string(), "m.slg".to_string(), text.to_string())];
        let p = load_sources(sources).unwrap_or_else(|e| panic!("{}", e.render()));
        let Ok(DeclRef::Type(t)) = p.find_decl("T") else { panic!("no T") };
        match &p.ty(t).def {
            TypeDef::Alias(Ty::Range(r)) => r.whole().unwrap_or_else(|e| panic!("{e:?}")),
            other => panic!("{other:?} is no range"),
        }
    }

    #[test]
    fn a_type_holds_what_the_constants_are() {
        let long = "const LAST: Int = FIRST + 2; const FIRST = (0x10); ";
        for (constants, ty, want) in [
            (long, "FIRST..=LAST", (16, 18)),
            (long, "-LAST..<-FIRST", (-18, -16)),
            (long, "0..<LAST ^ 2 mod 7", (0, 2)),
            (long, "0..<FIRST.min(LAST - 3).max(2)", (0, 15)),
            (long, "0..=FIRST.div(5, ceil)", (0, 4)),
            (long, "0..=(1 shl FIRST)", (0, 65_536)),
            (long, "0..=FIRST\u{b2}", (0, 256)),
            ("const REST: Time = 90s; ", "-REST..=REST", (-90_000_000_000, 90_000_000_000)),
        ] {
            assert_eq!(ends(&format!("{constants}type T = {ty};")), want, "{ty}");
        }
    }
}
