//! The layout of expressions.
//!
//! An expression that does not fit on its line breaks at its loosest
//! operators, each at the start of a line; only `implies` ends one, so that
//! the claim it leads to starts the next. A chain of calls breaks before each
//! `.name(`, a single call inside its brackets ([`super::list`]).

use super::Formatter;
use super::doc::{Doc, First};
use super::list::{Items, shape};
use crate::ast::{Arg, BinOp, Expr, ExprKind, LambdaBody, UnOp};

impl<'a> Formatter<'a> {
    /// `e` behind something on its line: the parts it breaks into go one level in.
    pub(super) fn tail(&mut self, e: &'a Expr) -> Doc<'a> {
        if is_chain(e) { self.expr(e).indent() } else { self.expr(e) }
    }

    /// `e` at the start of a line: the parts of a chain line up under it.
    pub(super) fn expr(&mut self, e: &'a Expr) -> Doc<'a> {
        match &e.kind {
            ExprKind::Name(_) | ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Text(_) => self.words.word(),
            ExprKind::Hole(_) => vec![self.words.word(), self.words.word()].into(),
            ExprKind::Group { args, .. } => match args.as_slice() {
                [only] => self.parentheses(only),
                _ => self.list(args, Items::Rows, Self::arg),
            },
            ExprKind::List(args) => {
                let is_row = |a: &Arg| matches!(a.value.kind, ExprKind::List(_) | ExprKind::Group { .. });
                let items =
                    if args.iter().any(|a| a.name.is_some() || is_row(a)) { Items::Rows } else { Items::Literal };
                self.list(args, items, Self::arg)
            }
            ExprKind::Field(..) | ExprKind::Call(..) | ExprKind::Index(..) => self.postfix(e),
            ExprKind::Unary(op, x) => {
                let mut docs = vec![self.words.word()];
                // `- -5`, not a mark of its own.
                if !is_sign(*op) || matches!(x.kind, ExprKind::Unary(inner, _) if is_sign(inner)) {
                    docs.push(Doc::Space);
                }
                docs.push(self.tail(x));
                docs.into()
            }
            ExprKind::Binary(op, l, r) => {
                let close = match op {
                    BinOp::RangeIncl | BinOp::RangeExcl => true,
                    BinOp::Mul | BinOp::Div | BinOp::Pow => self.in_unit,
                    _ => false,
                };
                match chain_of(*op) {
                    _ if close => vec![self.tail(l), self.words.word(), self.tail(r)].into(),
                    Some(BinOp::Implies) => self.implies(e),
                    Some(kind) => self.chain(e, kind),
                    None => vec![self.tail(l), Doc::Space, self.words.word(), Doc::Space, self.tail(r)].into(),
                }
            }
            ExprKind::Sup(x, _) => vec![self.tail(x), self.words.word()].into(),
            ExprKind::Compare(first, rest) => self.steps(first, rest.iter().map(|(_, x)| x).collect()),
            ExprKind::Lambda(params, body) => {
                let mut docs = vec![self.tail(params), Doc::Space, self.words.word()];
                docs.extend(self.words.trailing());
                match body {
                    LambdaBody::Block(b) => docs.extend([Doc::Space, self.block(b)]),
                    LambdaBody::Expr(x) if is_chain(x) => docs.push(self.expr(x).hang(First::Chain)),
                    LambdaBody::Expr(x) => docs.push(self.hanging(x)),
                }
                docs.into()
            }
            ExprKind::Arrow(..) | ExprKind::Else(..) => {
                let (first, rest) = left_spine(e, |x| match (&e.kind, &x.kind) {
                    (ExprKind::Arrow(..), ExprKind::Arrow(l, r)) | (ExprKind::Else(..), ExprKind::Else(l, r)) => {
                        Some((l, r))
                    }
                    _ => None,
                });
                self.steps(first, rest)
            }
            ExprKind::Cond(..) => self.cond(e),
            ExprKind::Fail(x) => vec![self.words.word(), Doc::Space, self.tail(x)].into(),
        }
    }

    /// `e` behind an `=` or a `=>`.
    pub(super) fn hanging(&mut self, e: &'a Expr) -> Doc<'a> {
        let first = match &e.kind {
            // `type Age = Int`, and below it `where ...`.
            ExprKind::Binary(BinOp::Where, ..) => First::Chain,
            ExprKind::List(_) => First::Brackets,
            _ => First::NextLine { opens: opens(e) },
        };
        self.expr(e).hang(first)
    }

    /// `a and b and c`: all on one line, or an operator at the start of each.
    fn chain(&mut self, e: &'a Expr, kind: BinOp) -> Doc<'a> {
        let (first, rest) = left_spine(e, |x| match &x.kind {
            ExprKind::Binary(op, l, r) if chain_of(*op) == Some(kind) => Some((l, r)),
            _ => None,
        });
        let mut docs = vec![self.tail(first)];
        for x in rest {
            self.operator(&mut docs);
            docs.push(self.tail(x));
        }
        Doc::from(docs).group()
    }

    /// The operator before the next operand, at the start of a line when the group breaks.
    fn operator(&mut self, docs: &mut Vec<Doc<'a>>) {
        docs.extend(self.words.trailing());
        docs.extend([Doc::Line, self.words.word(), Doc::Space]);
    }

    /// `premise implies`, and below it the claim, whose own parts line up with it.
    fn implies(&mut self, e: &'a Expr) -> Doc<'a> {
        let mut docs = Vec::new();
        let mut last = e;
        while let ExprKind::Binary(BinOp::Implies, l, r) = &last.kind {
            docs.extend([self.tail(l), Doc::Space, self.words.word()]);
            docs.extend(self.words.trailing());
            docs.push(Doc::Line);
            last = r;
        }
        docs.push(self.expr(last));
        Doc::from(docs).group()
    }

    /// `if a then b`, `else if c then d`, `else e`: one line, or one each.
    fn cond(&mut self, e: &'a Expr) -> Doc<'a> {
        let mut docs = Vec::new();
        let mut last = e;
        while let ExprKind::Cond(c, a, b) = &last.kind {
            let head = vec![self.words.word(), Doc::Space, self.tail(c)];
            let mut then = Vec::new();
            self.operator(&mut then);
            then.push(self.tail(a));
            docs.push(Doc::from(vec![head.into(), Doc::from(then).indent()]).group());
            self.operator(&mut docs);
            last = b;
        }
        docs.push(self.tail(last));
        Doc::from(docs).group()
    }

    /// `a == b`, `a -> b`, `a else b`: the operator goes to the next line with
    /// what follows it. Two steps or more take one line each.
    fn steps(&mut self, first: &'a Expr, rest: Vec<&'a Expr>) -> Doc<'a> {
        let first = self.tail(first);
        if let [only] = rest.as_slice() {
            let trailing = self.words.trailing();
            let right = Doc::from(vec![self.words.word(), Doc::Space, self.tail(only)]);
            let mut docs = vec![first];
            docs.extend(trailing);
            docs.push(right.hang(First::NextLine { opens: opens(only) }));
            return docs.into();
        }
        let mut steps = Vec::new();
        for x in rest {
            self.operator(&mut steps);
            steps.push(self.tail(x));
        }
        Doc::from(vec![first, Doc::from(steps).indent()]).group()
    }

    /// `a.b(c)[d].e(f)`: from two `.name(` on, a line may start at each.
    fn postfix(&mut self, e: &'a Expr) -> Doc<'a> {
        let mut steps = Vec::new();
        let mut root = e;
        while let ExprKind::Field(x, _) | ExprKind::Call(x, _) | ExprKind::Index(x, _) = &root.kind {
            steps.push(root);
            root = x;
        }
        steps.reverse();
        // `.name(`: a field that is called.
        let calls = |i: usize| {
            matches!(steps.get(i).map(|x| &x.kind), Some(ExprKind::Field(..)))
                && matches!(steps.get(i + 1).map(|x| &x.kind), Some(ExprKind::Call(..)))
        };
        let chained = (0..steps.len()).filter(|&i| calls(i)).count() > 1;
        let mut head = vec![self.expr(root)];
        let mut links = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            let doc = match &step.kind {
                ExprKind::Call(_, args) => self.list(args, shape(args, Items::Rows), Self::arg),
                ExprKind::Index(of, args) => {
                    let outside = std::mem::replace(&mut self.in_unit, is_unit(of, args));
                    let list = self.list(args, shape(args, Items::Rows), Self::arg);
                    self.in_unit = outside;
                    list
                }
                _ => {
                    if chained && calls(i) {
                        links.extend(self.words.trailing());
                        links.push(Doc::Soft);
                    }
                    vec![self.words.word(), self.words.word()].into()
                }
            };
            if links.is_empty() { head.push(doc) } else { links.push(doc) }
        }
        if links.is_empty() {
            return head.into();
        }
        head.push(Doc::from(links).indent());
        Doc::from(head).group()
    }
}

/// `((a op b) op c)` as `a` and `[b, c]`.
fn left_spine<'a>(e: &'a Expr, step: impl Fn(&'a Expr) -> Option<(&'a Expr, &'a Expr)>) -> (&'a Expr, Vec<&'a Expr>) {
    let mut first = e;
    let mut rest = Vec::new();
    while let Some((l, r)) = step(first) {
        rest.push(r);
        first = l;
    }
    rest.reverse();
    (first, rest)
}

/// The operators of one chain have one level: `a + b - c` is one chain, `a + b * c` is two.
fn chain_of(op: BinOp) -> Option<BinOp> {
    match op {
        BinOp::And | BinOp::Or | BinOp::Where | BinOp::Implies | BinOp::Bar => Some(op),
        BinOp::Add | BinOp::Sub => Some(BinOp::Add),
        BinOp::Mul | BinOp::Div | BinOp::Mod => Some(BinOp::Mul),
        _ => None,
    }
}

/// Breaks into parts that line up under its start.
pub(super) fn is_chain(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Binary(op, ..) => chain_of(*op).is_some(),
        ExprKind::Cond(..) => true,
        _ => false,
    }
}

/// Can start on a line and break further on: inside its brackets, or one level in.
fn opens(e: &Expr) -> bool {
    has_brackets(e) || matches!(e.kind, ExprKind::Compare(..) | ExprKind::Arrow(..) | ExprKind::Else(..))
}

/// Ends in brackets that can break: `f(x)`, `not [a, b]`, `x => { ... }`.
pub(super) fn has_brackets(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call(_, args) | ExprKind::Index(_, args) | ExprKind::List(args) | ExprKind::Group { args, .. } => {
            !args.is_empty()
        }
        ExprKind::Lambda(..) => true,
        ExprKind::Field(x, _) | ExprKind::Unary(_, x) | ExprKind::Fail(x) => has_brackets(x),
        _ => false,
    }
}

fn is_sign(op: UnOp) -> bool {
    matches!(op, UnOp::Neg | UnOp::Pos)
}

/// The brackets after `of` hold a unit: `9.81[m/s²]`, `(0, 1)[m/s]`, `Float[1/rad]`.
fn is_unit(of: &Expr, args: &[Arg]) -> bool {
    match &of.kind {
        ExprKind::Num(_) | ExprKind::Group { .. } => true,
        ExprKind::Name(n) => args.len() == 1 && n.starts_with(char::is_uppercase),
        _ => false,
    }
}
