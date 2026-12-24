//! What the text of a document alone tells: what folds, what is around a place, where its `use` items lead.

use crate::nodes::{self, Node};
use crate::place::{self, Lines};
use crate::state::State;
use crate::workspace::Doc;
use spec_lang_ir::LibFrom;
use spec_lang_syntax::ast::{File, Use};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Punct, TokenKind};
use spec_lang_syntax::{FileId, Span, parse_all};
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `textDocument/foldingRange`. A text with errors folds too: brackets do, and the declarations that can be read.
pub(crate) fn folds(text: &str) -> Json {
    let (tree, _) = parse_all(FileId(0), text);
    let mut folds = Folds { text, lines: Lines::of(text), found: BTreeMap::new() };
    folds.uses(&tree);
    folds.comments(&tree);
    folds.regions(&tree);
    folds.brackets();
    nodes::walk(&tree, &mut |node| {
        if let Node::Decl(d) = node {
            folds.span(d.kind.span.lo, d.span.hi);
        }
    });
    folds.json()
}

/// The last line of what folds, and what it is, by its first line, which stays: a line folds one thing.
struct Folds<'a> {
    text: &'a str,
    lines: Lines<'a>,
    found: BTreeMap<usize, (usize, Option<&'static str>)>,
}

impl Folds<'_> {
    fn add(&mut self, from: usize, to: usize, kind: Option<&'static str>) {
        if from < to {
            let known = self.found.entry(from).or_insert((to, kind));
            if known.0 < to {
                *known = (to, kind);
            }
        }
    }

    /// The lines of `lo..hi`. A bracket that begins the last of them stays in sight.
    fn span(&mut self, lo: u32, hi: u32) {
        let last = hi.saturating_sub(1);
        let (from, to) = (self.lines.line(lo), self.lines.line(last));
        let start = self.lines.start(to);
        let before = self.text.get(start..last as usize).unwrap_or("");
        let closes = self.text.get(last as usize..).is_some_and(|rest| rest.starts_with(['}', ')', ']', ';']));
        let stays = closes && before.trim_matches(|c: char| c.is_whitespace() || "})]".contains(c)).is_empty();
        self.add(from, if stays { to.saturating_sub(1) } else { to }, None);
    }

    fn brackets(&mut self) {
        let mut open = Vec::new();
        for token in lex(FileId(0), self.text) {
            match token.kind {
                TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => open.push(token.span.lo),
                TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => {
                    if let Some(lo) = open.pop() {
                        self.span(lo, token.span.hi);
                    }
                }
                _ => {}
            }
        }
    }

    fn uses(&mut self, tree: &File) {
        if let (Some(first), Some(last)) = (tree.uses.first(), tree.uses.last()) {
            let (from, to) = (self.lines.line(first.span.lo), self.lines.line(last.span.hi));
            self.add(from, to, Some("imports"));
        }
    }

    /// Comments on lines of their own, one below the other.
    fn comments(&mut self, tree: &File) {
        let own = tree.comments.iter().filter(|c| c.own_line && region(&c.text).is_none());
        let lines: Vec<usize> = own.map(|c| self.lines.line(c.span.lo)).collect();
        for run in lines.chunk_by(|a, b| a + 1 == *b) {
            if let [from, .., to] = run {
                self.add(*from, *to, Some("comment"));
            }
        }
    }

    /// `// #region` up to its `// #endregion`.
    fn regions(&mut self, tree: &File) {
        let mut open = Vec::new();
        for c in &tree.comments {
            match region(&c.text) {
                Some(true) => open.push(self.lines.line(c.span.lo)),
                Some(false) => {
                    if let Some(from) = open.pop() {
                        self.add(from, self.lines.line(c.span.lo), Some("region"));
                    }
                }
                None => {}
            }
        }
    }

    fn json(self) -> Json {
        let one = |(from, (to, kind)): (usize, (usize, Option<&str>))| {
            Object::new().set("startLine", from).set("endLine", to).set_opt("kind", kind)
        };
        self.found.into_iter().map(one).collect()
    }
}

/// Whether a comment begins a region, or ends one.
fn region(comment: &str) -> Option<bool> {
    let word = comment.trim_start_matches('/').split_whitespace().next()?;
    match word {
        "#region" => Some(true),
        "#endregion" => Some(false),
        _ => None,
    }
}

/// `textDocument/selectionRange`: for each place what holds it, from the word outward.
pub(crate) fn selections(text: &str, places: &[u32]) -> Json {
    let (tree, _) = parse_all(FileId(0), text);
    let lines = Lines::of(text);
    let all = Span::new(FileId(0), 0, u32::try_from(text.len()).unwrap_or(u32::MAX));
    let one = |offset: &u32| {
        let mut spans = vec![all];
        for node in nodes::around(&tree, *offset) {
            if spans.last() != Some(&node.span()) {
                spans.push(node.span());
            }
        }
        let wider = |outer: Option<Object>, span: Span| {
            Some(Object::new().set("range", lines.range(span.lo, span.hi)).set_opt("parent", outer))
        };
        spans.into_iter().fold(None, wider).unwrap_or_default()
    };
    places.iter().map(one).collect()
}

/// `textDocument/documentLink`: the file each `use` item is about, where there is one on this machine.
pub(crate) fn links(doc: &Doc, state: Option<&State>) -> Json {
    let (tree, _) = parse_all(FileId(0), &doc.text);
    let program = state.and_then(|s| s.program.as_ref()).map(|known| known.program());
    let library = |name: &str| -> Option<PathBuf> {
        let LibFrom::Dir(dir) = &program?.library(name)?.from else { return None };
        ["vocab.slg", "contract.slg"].map(|file| dir.join(file)).into_iter().find(|path| path.is_file())
    };
    let file = |u: &Use| {
        let names: Vec<&str> = u.path.segments.iter().map(|s| s.name.as_str()).collect();
        // The whole path is a module, or all but the declaration that it ends with.
        let module = |names: &[&str]| {
            let path = names.iter().fold(doc.dir.clone(), |dir, name| dir.join(name)).with_extension("slg");
            Some(path).filter(|path| !names.is_empty() && path.is_file())
        };
        module(&names).or_else(|| module(&names[..names.len().saturating_sub(1)])).or_else(|| library(names.first()?))
    };
    let link = |u: &Use| {
        let target = crate::uri::uri(&std::path::absolute(file(u)?).ok()?);
        let range = place::range(&doc.text, u.path.span.lo, u.path.span.hi);
        Some(Object::new().set("range", range).set("target", target))
    };
    tree.uses.iter().filter_map(link).collect()
}
