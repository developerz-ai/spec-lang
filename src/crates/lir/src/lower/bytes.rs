//! A machine word as bytes and back: `x.to_bytes(little)`, `u32.of_bytes(b, big)`.

use super::number::{int, is_plain, width};
use super::{Code, R};
use crate::node::{Block, Expr, ExprKind, Stmt, StmtKind};
use crate::{LTy, Prim};
use spec_lang_ir as ir;
use spec_lang_ir::num::Word;
use spec_lang_syntax::Span;

impl<'p> Code<'_, 'p> {
    /// `little` or `big` as whether it is `little`, a literal: a program cannot keep one.
    fn little(&self, e: &Expr) -> R<Expr> {
        match e.kind {
            ExprKind::Variant { tag, .. } => Ok(Expr::new(ExprKind::Bool(tag == 0), LTy::Bool, e.span)),
            _ => Err(self.unsupported(e.span, "an order of bytes that is not written here")),
        }
    }

    /// `x.to_bytes(order)` of a word.
    pub(super) fn to_bytes(&self, x: Expr, w: Word, order: &Expr, span: Span) -> R<Expr> {
        let args = vec![x, count(w, span), self.little(order)?];
        Ok(Expr::prim(Prim::BytesOfInt, args, LTy::Bytes, span))
    }

    /// `u32.of_bytes(b, order)`: the number, when there are as many bytes as the word has.
    pub(super) fn of_bytes(&mut self, w: Word, args: &'p [Option<ir::Expr>], span: Span) -> R<Expr> {
        let [Some(b), Some(order)] = args else { return Err(self.unsupported(span, "a word of no bytes")) };
        let (mut b, order) = (self.expr(b)?, self.expr(order)?);
        let ty = LTy::Word(w);
        let mut stmts = Vec::new();
        if !is_plain(&b) {
            let (name, at) = (self.name("b"), b.span);
            let kind = StmtKind::Let { name: name.clone(), mutable: false, ty: LTy::Bytes, check: None, value: b };
            stmts.push(Stmt::new(kind, at));
            b = Expr::new(ExprKind::Local(name), LTy::Bytes, at);
        }
        let size = Expr::prim(Prim::BytesSize, vec![b.clone()], LTy::Int, span);
        let [_, signed] = width(w, span);
        let number = Expr::prim(Prim::BytesInt, vec![b, self.little(&order)?, signed], ty.clone(), span);
        let refusal = ExprKind::Fail { name: "BadLayout".into(), ty: None, args: Vec::new() };
        let choice = ExprKind::If {
            cond: Box::new(Expr::prim(Prim::Eq, vec![size, count(w, span)], LTy::Bool, span)),
            then: Box::new(number),
            els: Box::new(Expr::new(refusal, LTy::Never, span)),
        };
        let choice = Expr::new(choice, ty.clone(), span);
        if stmts.is_empty() {
            return Ok(choice);
        }
        stmts.push(Stmt::new(StmtKind::Return(Some(choice)), span));
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span))
    }
}

/// How many bytes a word has.
fn count(w: Word, span: Span) -> Expr {
    int(w.bits() / 8, span)
}
