//! Expressions. The levels from `where` to `*` are one loop over [`level`];
//! what is looser and what is tighter has a function each.

use super::{PResult, Parser};
use crate::ast::{BinOp, CmpOp, Expr, ExprKind, Ident, LambdaBody, TextLit, UnOp};
use crate::span::Span;
use crate::token::{Punct, TokenKind, ascii_unit};

/// The grammar's levels of infix operators, loosest first.
mod level {
    /// `wexpr`
    pub(super) const WHERE: u8 = 0;
    /// `imp`
    pub(super) const IMPLIES: u8 = 1;
    /// `or_`
    pub(super) const OR: u8 = 2;
    /// `and_`
    pub(super) const AND: u8 = 3;
    /// `not_`: a prefix, so no infix operator has it.
    pub(super) const NOT: u8 = 4;
    /// `cmp`
    pub(super) const COMPARE: u8 = 5;
    /// `bar`
    pub(super) const BAR: u8 = 6;
    /// `bits`: one operator, not a chain.
    pub(super) const BITS: u8 = 7;
    /// `range`: one operator, not a chain.
    pub(super) const RANGE: u8 = 8;
    /// `sum`
    pub(super) const SUM: u8 = 9;
    /// `prod`
    pub(super) const PRODUCT: u8 = 10;
}

#[derive(Clone, Copy)]
enum Infix {
    Binary(BinOp),
    Compare(CmpOp),
}

impl Parser<'_> {
    /// `?expr: edge | edge "=>" expr | edge "=>" "{" stmt* "}"`.
    pub(super) fn expr(&mut self) -> PResult<Expr> {
        self.nest(|p| {
            p.spine(|p| {
                let e = p.last()?;
                p.after_last(e)
            })
        })
    }

    /// What may follow a `last` that begins an `expr`: `else`, then `->`, then `=>`.
    pub(super) fn after_last(&mut self, e: Expr) -> PResult<Expr> {
        let mut e = self.elses(e)?;
        while self.eat_punct(Punct::Arrow) {
            self.grow()?;
            let r = self.alt()?;
            let span = e.span.to(r.span);
            e = Expr::new(ExprKind::Arrow(Box::new(e), Box::new(r)), span);
        }
        if !self.eat_punct(Punct::FatArrow) {
            return Ok(e);
        }
        let body = if self.is_punct(Punct::LBrace) {
            LambdaBody::Block(self.block()?)
        } else {
            LambdaBody::Expr(Box::new(self.expr()?))
        };
        let span = self.span_from(e.span);
        Ok(Expr::new(ExprKind::Lambda(Box::new(e), body), span))
    }

    /// `?alt: wexpr | alt "else" last | cond | fail`.
    fn alt(&mut self) -> PResult<Expr> {
        self.spine(|p| {
            let e = p.last()?;
            p.elses(e)
        })
    }

    fn elses(&mut self, mut e: Expr) -> PResult<Expr> {
        while self.eat_kw_prefix("else") {
            self.grow()?;
            let r = self.last()?;
            let span = e.span.to(r.span);
            e = Expr::new(ExprKind::Else(Box::new(e), Box::new(r)), span);
        }
        Ok(e)
    }

    /// `?last: wexpr | fail | cond`.
    fn last(&mut self) -> PResult<Expr> {
        if self.is_kw("if") {
            let lo = self.bump().span;
            let c = self.wexpr()?;
            return self.cond_rest(lo, c);
        }
        if self.is_kw("fail") {
            let lo = self.bump().span;
            let e = self.wexpr()?;
            let span = lo.to(e.span);
            return Ok(Expr::new(ExprKind::Fail(Box::new(e)), span));
        }
        self.wexpr()
    }

    /// `cond: "if" wexpr "then" wexpr "else" last`, after the condition.
    pub(super) fn cond_rest(&mut self, lo: Span, c: Expr) -> PResult<Expr> {
        if !self.eat_kw_prefix("then") {
            return Err(self.expected("`then`"));
        }
        let a = self.wexpr()?;
        if !self.eat_kw_prefix("else") {
            return Err(self.expected("`else`"));
        }
        let b = self.nest(Self::last)?;
        let span = lo.to(b.span);
        Ok(Expr::new(ExprKind::Cond(Box::new(c), Box::new(a), Box::new(b)), span))
    }

    /// `?wexpr`: a value without `else`, `->`, `=>`, `fail` or `if` at its top.
    pub(super) fn wexpr(&mut self) -> PResult<Expr> {
        self.infix(level::WHERE)
    }

    /// `?bar`: a pattern.
    pub(super) fn bar(&mut self) -> PResult<Expr> {
        self.infix(level::BAR)
    }

    /// An expression whose infix operators are of level `min` or tighter.
    fn infix(&mut self, min: u8) -> PResult<Expr> {
        self.spine(|p| p.infix_here(min))
    }

    fn infix_here(&mut self, min: u8) -> PResult<Expr> {
        // The tightest level an operator may have here: an operand on the
        // right has taken what is tighter, and some levels allow one operator.
        let mut max = level::PRODUCT;
        let mut e = if min <= level::NOT && (self.is_kw("not") || self.is_punct(Punct::NotSym)) {
            max = level::AND;
            let lo = self.bump().span;
            let e = self.nest(|p| p.infix(level::NOT))?;
            let span = lo.to(e.span);
            Expr::new(ExprKind::Unary(UnOp::Not, Box::new(e)), span)
        } else {
            self.un()?
        };
        while let Some((level, op)) = self.eat_infix(min, max) {
            self.grow()?;
            match op {
                Infix::Binary(op) => {
                    let r = match level {
                        level::IMPLIES => self.nest(|p| p.infix(level::IMPLIES))?,
                        tightest => self.infix(tightest + 1)?,
                    };
                    e = bin(op, e, r);
                    let once = matches!(level, level::IMPLIES | level::BITS | level::RANGE);
                    max = if once { level - 1 } else { level };
                }
                Infix::Compare(op) => {
                    let mut rest = vec![(op, self.bar()?)];
                    while let Some((_, Infix::Compare(op))) = self.eat_infix(level::COMPARE, level::COMPARE) {
                        rest.push((op, self.bar()?));
                    }
                    let span = rest.last().map_or(e.span, |(_, r)| e.span.to(r.span));
                    e = Expr::new(ExprKind::Compare(Box::new(e), rest), span);
                    max = level::AND;
                }
            }
        }
        Ok(e)
    }

    /// Take the infix operator at the cursor if its level is in `min..=max`.
    fn eat_infix(&mut self, min: u8, max: u8) -> Option<(u8, Infix)> {
        use Infix::{Binary, Compare};
        let allowed = |level: u8| (min..=max).contains(&level);
        let t = self.tok();
        let found = match t.kind {
            TokenKind::Punct(p) => match p {
                Punct::ImpliesSym => (level::IMPLIES, Binary(BinOp::Implies)),
                Punct::OrSym => (level::OR, Binary(BinOp::Or)),
                Punct::AndSym => (level::AND, Binary(BinOp::And)),
                Punct::EqEq => (level::COMPARE, Compare(CmpOp::Eq)),
                Punct::NotEq => (level::COMPARE, Compare(CmpOp::Ne)),
                Punct::Lt => (level::COMPARE, Compare(CmpOp::Lt)),
                Punct::Le => (level::COMPARE, Compare(CmpOp::Le)),
                Punct::Gt => (level::COMPARE, Compare(CmpOp::Gt)),
                Punct::Ge => (level::COMPARE, Compare(CmpOp::Ge)),
                Punct::Elem => (level::COMPARE, Compare(CmpOp::In)),
                Punct::Bar => (level::BAR, Binary(BinOp::Bar)),
                Punct::RangeIncl => (level::RANGE, Binary(BinOp::RangeIncl)),
                Punct::RangeExcl => (level::RANGE, Binary(BinOp::RangeExcl)),
                Punct::PlusMinus => (level::RANGE, Binary(BinOp::PlusMinus)),
                Punct::Plus => (level::SUM, Binary(BinOp::Add)),
                Punct::Minus => (level::SUM, Binary(BinOp::Sub)),
                Punct::Star => (level::PRODUCT, Binary(BinOp::Mul)),
                Punct::Slash => (level::PRODUCT, Binary(BinOp::Div)),
                _ => return None,
            },
            TokenKind::Word | TokenKind::Text => {
                // A name could not stand here, but the grammar gives these a word's end.
                let whole = [
                    ("implies", level::IMPLIES, Binary(BinOp::Implies)),
                    ("or", level::OR, Binary(BinOp::Or)),
                    ("and", level::AND, Binary(BinOp::And)),
                    ("in", level::COMPARE, Compare(CmpOp::In)),
                ];
                if let Some(&(_, level, op)) = whole.iter().find(|(kw, ..)| self.is_kw(kw)) {
                    (level, op)
                } else {
                    let prefixes = [
                        ("where", level::WHERE, BinOp::Where),
                        ("band", level::BITS, BinOp::Band),
                        ("bor", level::BITS, BinOp::Bor),
                        ("bxor", level::BITS, BinOp::Bxor),
                        ("shl", level::BITS, BinOp::Shl),
                        ("shr", level::BITS, BinOp::Shr),
                        ("mod", level::PRODUCT, BinOp::Mod),
                    ];
                    let &(kw, level, op) = prefixes.iter().find(|(kw, ..)| self.at_kw_prefix(kw))?;
                    return (allowed(level) && self.eat_kw_prefix(kw)).then_some((level, Binary(op)));
                }
            }
            _ => return None,
        };
        if !allowed(found.0) {
            return None;
        }
        self.bump();
        Some(found)
    }

    /// `?un: pow | SIGN un | ("own"|"ref"|"mut") un`, `?pow: post | post "^" un | post SUP`.
    fn un(&mut self) -> PResult<Expr> {
        let t = self.tok();
        let prefix = match t.kind {
            TokenKind::Punct(Punct::Minus) => Some(UnOp::Neg),
            TokenKind::Punct(Punct::Plus) => Some(UnOp::Pos),
            TokenKind::Word => match self.text_of(t) {
                "own" => Some(UnOp::Own),
                "ref" => Some(UnOp::Ref),
                "mut" => Some(UnOp::Mut),
                _ => None,
            },
            _ => None,
        };
        if let Some(op) = prefix {
            self.bump();
            let e = self.nest(Self::un)?;
            let span = t.span.to(e.span);
            return Ok(Expr::new(ExprKind::Unary(op, Box::new(e)), span));
        }
        let e = self.post()?;
        if self.eat_punct(Punct::Caret) {
            let r = self.nest(Self::un)?;
            return Ok(bin(BinOp::Pow, e, r));
        }
        for (p, n) in [(Punct::Sup2, 2), (Punct::Sup3, 3)] {
            if self.eat_punct(p) {
                let span = self.span_from(e.span);
                return Ok(Expr::new(ExprKind::Sup(Box::new(e), n), span));
            }
        }
        Ok(e)
    }

    /// `?post: atom | post "." NAME | post "(" args? ")" | post "[" args "]"`.
    fn post(&mut self) -> PResult<Expr> {
        self.spine(Self::post_here)
    }

    fn post_here(&mut self) -> PResult<Expr> {
        let mut e = self.atom()?;
        loop {
            let TokenKind::Punct(p @ (Punct::Dot | Punct::LParen | Punct::LBracket)) = self.tok().kind else {
                return Ok(e);
            };
            self.bump();
            self.grow()?;
            let callee = Box::new(e);
            let lo = callee.span;
            let kind = match p {
                Punct::Dot => ExprKind::Field(callee, self.expect_name()?),
                Punct::LParen => {
                    let args = if self.is_punct(Punct::RParen) { Vec::new() } else { self.args()? };
                    self.expect_punct(Punct::RParen)?;
                    ExprKind::Call(callee, args)
                }
                _ => {
                    let args = self.args()?;
                    self.expect_punct(Punct::RBracket)?;
                    ExprKind::Index(callee, args)
                }
            };
            e = Expr::new(kind, self.span_from(lo));
        }
    }

    /// `?atom: NAME | NUM | TEXT | "?" NAME | "(" args? ")" | "[" args? "]"`.
    fn atom(&mut self) -> PResult<Expr> {
        let t = self.tok();
        match t.kind {
            TokenKind::Word => {
                self.bump();
                Ok(Expr::new(ExprKind::Name(self.text_of(t).to_string()), t.span))
            }
            TokenKind::Num => {
                self.bump();
                Ok(Expr::new(ExprKind::Num(ascii_unit(self.text_of(t))), t.span))
            }
            TokenKind::Text => {
                let lit = self.text_lit()?;
                Ok(Expr::new(ExprKind::Text(lit), t.span))
            }
            TokenKind::Punct(Punct::Question) => {
                self.bump();
                let name: Ident = self.expect_name()?;
                Ok(Expr::new(ExprKind::Hole(name), self.span_from(t.span)))
            }
            TokenKind::Punct(Punct::LParen) => {
                self.bump();
                let (args, comma) =
                    if self.is_punct(Punct::RParen) { (Vec::new(), false) } else { self.args_with_trailing()? };
                self.expect_punct(Punct::RParen)?;
                let trailing_comma = comma && args.len() == 1;
                Ok(Expr::new(ExprKind::Group { args, trailing_comma }, self.span_from(t.span)))
            }
            TokenKind::Punct(Punct::LBracket) => {
                self.bump();
                let args = if self.is_punct(Punct::RBracket) { Vec::new() } else { self.args()? };
                self.expect_punct(Punct::RBracket)?;
                Ok(Expr::new(ExprKind::List(args), self.span_from(t.span)))
            }
            _ => Err(self.expected("an expression")),
        }
    }

    /// The `TEXT` token at the cursor.
    pub(super) fn text_lit(&mut self) -> PResult<TextLit> {
        let t = self.tok();
        if t.kind != TokenKind::Text {
            return Err(self.expected("a text literal"));
        }
        self.bump();
        let s = self.text_of(t);
        let q = s.find('"').unwrap_or(0);
        let prefix = if q == 0 { None } else { s.get(..q).map(str::to_string) };
        let raw = s.get(q + 1..s.len().saturating_sub(1)).unwrap_or("").to_string();
        let raw_offset = t.span.lo + crate::span::to_u32(q + 1);
        Ok(TextLit { prefix, raw, raw_offset, span: t.span })
    }
}

fn bin(op: BinOp, l: Expr, r: Expr) -> Expr {
    let span = l.span.to(r.span);
    Expr::new(ExprKind::Binary(op, Box::new(l), Box::new(r)), span)
}
