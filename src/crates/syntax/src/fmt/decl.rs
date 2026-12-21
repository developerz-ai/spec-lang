//! The layout of a file: `use` lines and declarations.

use super::Formatter;
use super::doc::{Doc, STEP, WIDTH};
use super::stmt::Rows;
use crate::ast::{Body, Decl, File, Path, ResultSep, Tail, Use, Value};

impl<'a> Formatter<'a> {
    /// `file: use* decl*`, then the comments after them.
    pub(super) fn file(mut self, file: &'a File) -> Doc<'a> {
        let mut rows = Rows::default();
        for u in &file.uses {
            self.row(&mut rows, |f| f.use_decl(u), |_| false);
        }
        if !file.uses.is_empty() {
            rows.set_apart();
        }
        self.decls(&mut rows, &file.decls);
        self.last_comments(&mut rows);
        if rows.is_empty() {
            return rows.into_doc();
        }
        vec![rows.into_doc(), Doc::Hard].into()
    }

    fn use_decl(&mut self, u: &'a Use) -> Doc<'a> {
        vec![self.words.word(), Doc::Space, self.path(&u.path), self.words.separator()].into()
    }

    pub(super) fn path(&mut self, p: &'a Path) -> Doc<'a> {
        (1..p.segments.len() * 2).map(|_| self.words.word()).collect::<Vec<_>>().into()
    }

    /// Declarations of several lines have an empty line around them; between
    /// two of one line the author decides.
    fn decls(&mut self, rows: &mut Rows<'a>, decls: &'a [Decl]) {
        let room = WIDTH.saturating_sub(self.level * STEP);
        for d in decls {
            self.row(rows, |f| f.decl(d), |doc| doc.breaks() || doc.width() > room);
        }
    }

    /// `decl: note* "pub"? path NAME generics? params? result? tail`.
    fn decl(&mut self, d: &'a Decl) -> Doc<'a> {
        let mut docs = Vec::new();
        for n in &d.notes {
            docs.push(self.note(n));
            docs.extend(self.words.trailing());
            docs.push(Doc::Hard);
        }
        if d.is_pub {
            docs.extend([self.words.word(), Doc::Space]);
        }
        docs.extend([self.path(&d.kind), Doc::Space, self.words.word()]);
        for params in [&d.generics, &d.params].into_iter().flatten() {
            docs.push(self.params(params));
        }
        if let Some(result) = &d.result {
            if result.sep == ResultSep::Arrow {
                docs.push(Doc::Space);
            }
            docs.extend([self.words.word(), Doc::Space, self.tail(&result.ty)]);
        }
        match &d.tail {
            Tail::Semi => docs.push(self.words.separator()),
            Tail::Children(children) => {
                self.level += 1;
                docs.extend([Doc::Space, self.braces(|f, rows| f.decls(rows, children))]);
                self.level -= 1;
            }
            Tail::Body(body) => {
                docs.extend([Doc::Space, self.words.word()]);
                self.body(&mut docs, body, d.kind.dotted() == "law");
            }
        }
        docs.into()
    }

    /// `body: value | "machine" "{" stmt* "}" | "foreign" NAME TEXT ";"`. A claim has lines of its own.
    fn body(&mut self, docs: &mut Vec<Doc<'a>>, body: &'a Body, is_claim: bool) {
        match body {
            Body::Value(Value::Expr(e)) if is_claim => {
                docs.extend(self.words.trailing());
                docs.push(Doc::from(vec![Doc::Hard, self.expr(e)]).indent());
                docs.push(self.words.separator());
            }
            Body::Value(Value::Block(b)) => docs.extend([Doc::Space, self.open_block(b)]),
            Body::Value(value) => self.value(docs, value),
            Body::Machine(b) => docs.extend([Doc::Space, self.words.word(), Doc::Space, self.open_block(b)]),
            Body::Foreign { .. } => {
                for _ in 0..3 {
                    docs.extend([Doc::Space, self.words.word()]);
                }
                docs.push(self.words.separator());
            }
        }
    }
}
