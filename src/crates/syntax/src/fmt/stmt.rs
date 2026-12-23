//! The layout of values, statements, blocks and `match`.

use super::Formatter;
use super::doc::Doc;
use crate::ast::{Arm, Block, Else, Expr, ExprKind, IfStmt, Match, Stmt, StmtKind, Value};

/// Rows on lines of their own, and the comments between them.
#[derive(Default)]
pub(super) struct Rows<'a> {
    docs: Vec<Doc<'a>>,
    /// An empty line follows the last row whatever the author wrote.
    apart: bool,
}

impl<'a> Rows<'a> {
    fn add(&mut self, blank: bool, doc: Doc<'a>) {
        if !self.docs.is_empty() {
            self.docs.push(if blank { Doc::Blank } else { Doc::Hard });
        }
        self.docs.push(doc);
    }

    /// The next row starts after an empty line.
    pub(super) fn set_apart(&mut self) {
        self.apart = true;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    pub(super) fn into_doc(self) -> Doc<'a> {
        self.docs.into()
    }
}

impl<'a> Formatter<'a> {
    /// The next row, whose words `row` takes. `apart` says whether empty lines set it apart.
    pub(super) fn row(
        &mut self,
        rows: &mut Rows<'a>,
        row: impl FnOnce(&mut Self) -> Doc<'a>,
        apart: impl FnOnce(&Doc) -> bool,
    ) {
        let mut above: Vec<_> = std::iter::from_fn(|| self.words.leading()).collect();
        let mut blank = self.words.blank();
        let doc = row(self);
        let apart = apart(&doc);
        if (apart || rows.apart) && !blank && !above.iter().any(|c| c.blank) {
            // The comments right above a row belong to it.
            *above.first_mut().map_or(&mut blank, |c| &mut c.blank) = true;
        }
        for c in above {
            rows.add(c.blank, c.doc);
        }
        rows.add(blank, doc);
        rows.docs.extend(self.words.trailing());
        rows.apart = apart;
    }

    /// The comments after the last row.
    pub(super) fn last_comments(&mut self, rows: &mut Rows<'a>) {
        while let Some(c) = self.words.leading() {
            rows.add(c.blank, c.doc);
        }
    }

    /// `{`, rows, `}`, always on lines of their own.
    pub(super) fn braces(&mut self, fill: impl FnOnce(&mut Self, &mut Rows<'a>)) -> Doc<'a> {
        let mut docs = vec![self.words.word()];
        docs.extend(self.words.trailing());
        let mut rows = Rows::default();
        fill(self, &mut rows);
        self.last_comments(&mut rows);
        if docs.len() == 1 && rows.is_empty() {
            docs.push(self.words.word());
            return docs.into();
        }
        let inner = Doc::from(vec![Doc::Hard, rows.into_doc()]);
        docs.extend([inner.indent(), Doc::Hard, self.words.word()]);
        docs.into()
    }

    /// `{ stmt }` on one line where it fits, any other block open.
    pub(super) fn block(&mut self, b: &'a Block) -> Doc<'a> {
        match self.one_statement(b) {
            Some(s) => self.closed(s).group(),
            None => self.open_block(b),
        }
    }

    /// `keyword header { ... }`: the block is on the line only if all of it is.
    fn headed(&mut self, mut docs: Vec<Doc<'a>>, header: &'a Expr, b: &'a Block) -> Doc<'a> {
        docs.extend([self.header(header), self.block(b).ungroup()]);
        Doc::from(docs).group()
    }

    pub(super) fn open_block(&mut self, b: &'a Block) -> Doc<'a> {
        self.braces(|f, rows| {
            for s in &b.stmts {
                f.row(rows, |f| f.stmt(s), |_| false);
            }
        })
    }

    /// The only statement of a block that one line can hold.
    fn one_statement(&self, b: &'a Block) -> Option<&'a Stmt> {
        let [only] = b.stmts.as_slice() else { return None };
        let simple = match &only.kind {
            StmtKind::Let { value, .. } | StmtKind::Return(Some(value)) | StmtKind::Assign { value, .. } => {
                matches!(value, Value::Expr(_))
            }
            StmtKind::Return(None) | StmtKind::Assert(_) | StmtKind::Expr(_) => true,
            StmtKind::For { .. } | StmtKind::While { .. } | StmtKind::If(_) | StmtKind::Match(_) => false,
        };
        (simple && !self.words.has_comment(b.span)).then_some(only)
    }

    /// `{ stmt }`, breaking with the group it is in.
    fn closed(&mut self, s: &'a Stmt) -> Doc<'a> {
        let open = self.words.word();
        let inner = Doc::from(vec![Doc::Line, self.stmt(s)]);
        vec![open, inner.indent(), Doc::Line, self.words.word()].into()
    }

    /// What stands between a keyword and its `{`, which starts a line of its own when that broke into lines.
    fn header(&mut self, e: &'a Expr) -> Doc<'a> {
        let in_brackets = matches!(e.kind, ExprKind::List(_) | ExprKind::Group { .. });
        match self.tail(e) {
            lines if lines.is_group() && !in_brackets => {
                vec![Doc::Space, Doc::from(vec![lines.ungroup(), Doc::Line]).group()].into()
            }
            doc => vec![Doc::Space, doc, Doc::Space].into(),
        }
    }

    /// `"match" expr "{" arm* "}"`.
    pub(super) fn match_expr(&mut self, m: &'a Match) -> Doc<'a> {
        let mut docs = vec![self.words.word(), self.header(&m.scrutinee)];
        docs.push(self.braces(|f, rows| {
            for a in &m.arms {
                f.row(rows, |f| f.arm(a), |_| false);
            }
        }));
        docs.into()
    }

    /// `arm: bar "=>" value`.
    fn arm(&mut self, a: &'a Arm) -> Doc<'a> {
        let mut docs = vec![self.tail(&a.pattern), Doc::Space, self.words.word()];
        self.value(&mut docs, &a.value);
        docs.into()
    }

    /// What follows an `=` or a `=>`, with its `;`.
    pub(super) fn value(&mut self, docs: &mut Vec<Doc<'a>>, v: &'a Value) {
        docs.extend(self.words.trailing());
        match v {
            Value::Expr(e) => {
                docs.push(self.hanging(e));
                docs.push(self.words.separator());
            }
            Value::Block(b) => docs.extend([Doc::Space, self.block(b)]),
            Value::Match(m) => docs.extend([Doc::Space, self.match_expr(m)]),
        }
    }

    fn stmt(&mut self, s: &'a Stmt) -> Doc<'a> {
        let mut docs = Vec::new();
        match &s.kind {
            StmtKind::Let { ty, value, .. } => {
                docs.extend([self.words.word(), Doc::Space, self.words.word()]);
                if let Some(ty) = ty {
                    docs.extend([self.words.word(), Doc::Space, self.tail(ty)]);
                }
                docs.extend([Doc::Space, self.words.word()]);
                self.value(&mut docs, value);
            }
            StmtKind::Return(None) => docs.extend([self.words.word(), self.words.separator()]),
            StmtKind::Return(Some(Value::Expr(e))) | StmtKind::Assert(e) => {
                docs.extend([self.words.word(), Doc::Space, self.tail(e), self.words.separator()]);
            }
            StmtKind::Return(Some(value)) => {
                docs.push(self.words.word());
                self.value(&mut docs, value);
            }
            StmtKind::Expr(e) => docs.extend([self.tail(e), self.words.separator()]),
            StmtKind::Assign { place, value } => {
                docs.extend([self.tail(place), Doc::Space, self.words.word()]);
                self.value(&mut docs, value);
            }
            StmtKind::For { iter, body, .. } => {
                docs.extend([self.words.word(), Doc::Space, self.words.word(), Doc::Space, self.words.word()]);
                return self.headed(docs, iter, body);
            }
            StmtKind::While { cond, body } => {
                docs.push(self.words.word());
                return self.headed(docs, cond, body);
            }
            StmtKind::If(s) => return self.if_stmt(s),
            StmtKind::Match(m) => return self.match_expr(m),
        }
        docs.into()
    }

    /// On one line when it has at most two blocks of one statement, else every block open.
    fn if_stmt(&mut self, s: &'a IfStmt) -> Doc<'a> {
        let then = self.one_statement(&s.then);
        let short = match (&s.els, then) {
            (None, Some(then)) => Some((then, None)),
            (Some(Else::Block(b)), Some(then)) => self.one_statement(b).map(|els| (then, Some(els))),
            _ => None,
        };
        let mut docs = vec![self.words.word(), self.header(&s.cond)];
        if let Some((then, els)) = short {
            docs.push(self.closed(then));
            if let Some(els) = els {
                docs.extend([Doc::Space, self.words.word(), Doc::Space, self.closed(els)]);
            }
            return Doc::from(docs).group();
        }
        docs.push(self.open_block(&s.then));
        let mut els = s.els.as_ref();
        while let Some(branch) = els {
            docs.extend([Doc::Space, self.words.word()]);
            els = match branch {
                Else::If(s) => {
                    docs.extend([Doc::Space, self.words.word(), self.header(&s.cond), self.open_block(&s.then)]);
                    s.els.as_ref()
                }
                Else::Block(b) => {
                    docs.extend([Doc::Space, self.open_block(b)]);
                    None
                }
            };
        }
        docs.into()
    }
}
