//! The layout of what stands between two brackets: arguments, parameters,
//! list literals, notes. It fits on the line, or each item has one.

use super::Formatter;
use super::doc::Doc;
use super::expr::has_brackets;
use crate::ast::{Arg, Expr, ExprKind, Note, Param};
use crate::token::Punct;

/// Items of a list literal up to this wide share lines when the list breaks.
const SHORT: usize = 20;

/// How the items between two brackets are laid out when they do not fit on the line.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Items {
    /// One per line.
    Rows,
    /// As many to a line as fit.
    Fill,
    /// [`Items::Fill`] when all of them are short, else [`Items::Rows`].
    Literal,
    /// The only item stays at the brackets and breaks inside its own.
    Hug,
}

impl<'a> Formatter<'a> {
    /// `note: "@" path ("(" args? ")")?`.
    pub(super) fn note(&mut self, n: &'a Note) -> Doc<'a> {
        let mut docs = vec![self.words.word()];
        docs.extend((1..n.path.segments.len() * 2).map(|_| self.words.word()));
        if let Some(args) = &n.args {
            let items = if args.iter().all(is_path) { Items::Fill } else { shape(args, Items::Rows) };
            docs.push(self.list(args, items, Self::arg));
        }
        docs.into()
    }

    /// `generics` and `params`.
    pub(super) fn params(&mut self, params: &'a [Param]) -> Doc<'a> {
        let items = match params {
            // `app Todo(rules: [...])`
            [Param { ty: Some(Expr { kind: ExprKind::List(_), .. }), default: None, .. }] => Items::Hug,
            _ => Items::Rows,
        };
        self.list(params, items, Self::param)
    }

    /// `param: note* NAME (":" expr)? ("=" expr)?`.
    fn param(&mut self, p: &'a Param) -> Doc<'a> {
        let mut docs = Vec::new();
        for n in &p.notes {
            docs.extend([self.note(n), Doc::Space]);
        }
        docs.push(self.words.word());
        if let Some(ty) = &p.ty {
            docs.extend([self.words.word(), Doc::Space, self.tail(ty)]);
        }
        if let Some(default) = &p.default {
            docs.extend([Doc::Space, self.words.word(), Doc::Space, self.tail(default)]);
        }
        docs.into()
    }

    /// `arg: (NAME ":")? expr`.
    pub(super) fn arg(&mut self, a: &'a Arg) -> Doc<'a> {
        if a.name.is_none() {
            return self.tail(&a.value);
        }
        vec![self.words.word(), self.words.word(), Doc::Space, self.tail(&a.value)].into()
    }

    /// `( arg )` and the tuple of one, `( arg , )`: a comma here is not layout.
    pub(super) fn parentheses(&mut self, only: &'a Arg) -> Doc<'a> {
        let mut docs = vec![self.words.word(), self.arg(only)];
        if self.words.at(Punct::Comma) {
            docs.push(self.words.separator());
        }
        docs.push(self.words.word());
        docs.into()
    }

    /// `open (item ("," item)* ","?)? close`.
    pub(super) fn list<T>(&mut self, items: &'a [T], shape: Items, item: fn(&mut Self, &'a T) -> Doc<'a>) -> Doc<'a> {
        let open = self.words.word();
        let after_open = self.words.trailing();
        let mut commented = after_open.is_some();
        let mut last_comma = false;
        let mut rows: Vec<(Vec<Doc>, Doc, Option<Doc>)> = Vec::new();
        for x in items {
            let before: Vec<Doc> = std::iter::from_fn(|| self.words.leading()).map(|c| c.doc).collect();
            let doc = item(self, x);
            last_comma = self.words.at(Punct::Comma);
            if last_comma {
                self.words.separator();
            }
            let after = self.words.trailing();
            commented |= !before.is_empty() || after.is_some();
            rows.push((before, doc, after));
        }
        let end: Vec<Doc> = std::iter::from_fn(|| self.words.leading()).map(|c| c.doc).collect();
        commented |= !end.is_empty();
        let close = self.words.word();

        let vertical = commented || last_comma;
        if rows.is_empty() && !commented {
            return vec![open, close].into();
        }
        if shape == Items::Hug && !vertical {
            let only = rows.into_iter().map(|(_, doc, _)| doc).collect::<Vec<_>>();
            return vec![open, only.into(), close].into();
        }
        let short = || rows.iter().all(|(_, doc, _)| !doc.breaks() && doc.width() <= SHORT);
        let fill = !commented && (shape == Items::Fill || shape == Items::Literal && short());
        let count = rows.len();
        let mut inner: Vec<Doc> = Vec::new();
        for (i, (before, doc, after)) in rows.into_iter().enumerate() {
            let last = i + 1 == count;
            if fill {
                inner.push(if last { doc } else { vec![doc, Doc::text(",")].into() });
                continue;
            }
            inner.push(if i == 0 { Doc::Soft } else { Doc::Line });
            inner.extend(before);
            inner.extend([doc, if last { Doc::LastComma } else { Doc::text(",") }]);
            inner.extend(after);
        }
        if fill {
            inner = vec![Doc::Soft, Doc::Fill(inner), Doc::LastComma];
        }
        if !end.is_empty() {
            inner.push(Doc::Soft);
            inner.extend(end);
        }
        let mut docs = vec![open];
        docs.extend(after_open);
        docs.extend([Doc::from(inner).indent(), Doc::Soft, close]);
        if vertical { Doc::from(docs).open_group() } else { Doc::from(docs).group() }
    }
}

/// `items`, but for an only argument that has brackets of its own to break in, or no break at all.
pub(super) fn shape(args: &[Arg], items: Items) -> Items {
    match args {
        [only] if has_brackets(&only.value) || matches!(only.value.kind, ExprKind::Text(_)) => Items::Hug,
        _ => items,
    }
}

/// `a.b.c`.
fn is_path(a: &Arg) -> bool {
    let mut e = &a.value;
    while let ExprKind::Field(x, _) = &e.kind {
        e = x;
    }
    a.name.is_none() && matches!(e.kind, ExprKind::Name(_))
}
