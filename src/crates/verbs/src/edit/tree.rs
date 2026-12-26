//! The texts of a project as they are written: which declaration stands where. It asks nothing of the meaning of a
//! name, so it serves a program in which some mean nothing yet.

use super::refused::{error, unread};
use crate::project::module_of;
use spec_lang_diag::Diag;
use spec_lang_ir::{CORE_KINDS, Texts, nearest};
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, Token, TokenKind};
use spec_lang_syntax::{Diagnostic, FileId, Span, ast, parse_all};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) files: Vec<File>,
}

/// One text. The spans of its tree and errors name it by its place in [`Tree::files`].
#[derive(Debug)]
pub(crate) struct File {
    pub(crate) path: PathBuf,
    pub(crate) module: String,
    pub(crate) text: String,
    pub(crate) ast: ast::File,
    pub(crate) errors: Vec<Diagnostic>,
}

/// Where a declaration stands: its file, its place among the declarations there, then among those written inside it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct At {
    pub(crate) file: usize,
    pub(crate) path: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Module(usize),
    Decl(At),
}

impl File {
    pub(crate) fn read(id: usize, path: &Path, text: String) -> File {
        let file = FileId(u32::try_from(id).unwrap_or(u32::MAX));
        let (ast, errors) = parse_all(file, &text);
        File { path: path.to_path_buf(), module: module_of(path), text, ast, errors }
    }

    /// The words from byte `from` on.
    fn words(&self, from: u32) -> impl Iterator<Item = Token> {
        lex_from(self.ast.span.file, &self.text, from as usize).into_iter()
    }

    /// The first `p` from byte `from` on.
    pub(crate) fn next(&self, from: u32, p: Punct) -> Option<Span> {
        self.words(from).find(|t| t.kind == TokenKind::Punct(p)).map(|t| t.span)
    }

    /// The comma behind something that ends at byte `from`, when that is the next word.
    pub(crate) fn comma(&self, from: u32) -> Option<Span> {
        self.words(from).next().filter(|t| t.kind == TokenKind::Punct(Punct::Comma)).map(|t| t.span)
    }

    pub(crate) fn slice(&self, span: Span) -> &str {
        self.text.get(span.lo as usize..span.hi as usize).unwrap_or("")
    }

    pub(crate) fn decl(&self, path: &[usize]) -> Option<&ast::Decl> {
        let (first, inner) = path.split_first()?;
        inner.iter().try_fold(self.ast.decls.get(*first)?, |d, i| match &d.tail {
            ast::Tail::Children(children) => children.get(*i),
            _ => None,
        })
    }

    /// Every declaration with its place and its name in the module, `Bitmap.clear` for one written inside `Bitmap`. A
    /// template may call a type and a state `this`: the state is `this#state`.
    fn decls(&self) -> Vec<(Vec<usize>, String)> {
        fn walk(decls: &[ast::Decl], outer: &[usize], prefix: &str, out: &mut Vec<(Vec<usize>, String)>) {
            for (i, d) in decls.iter().enumerate() {
                let is = |d: &ast::Decl, kind: &str| d.kind.dotted() == kind;
                let twin = is(d, "state") && decls.iter().any(|x| is(x, "type") && x.name.name == d.name.name);
                let name = format!("{prefix}{}{}", d.name.name, if twin { "#state" } else { "" });
                let at = [outer, &[i]].concat();
                out.push((at.clone(), name.clone()));
                if let ast::Tail::Children(children) = &d.tail {
                    walk(children, &at, &format!("{name}."), out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.ast.decls, &[], "", &mut out);
        out
    }
}

impl Tree {
    pub(crate) fn of(texts: &Texts) -> Tree {
        let read = |(i, (path, text)): (usize, (&PathBuf, &String))| File::read(i, path, text.clone());
        Tree { files: texts.iter().enumerate().map(read).collect() }
    }

    pub(crate) fn decl(&self, at: &At) -> Option<&ast::Decl> {
        self.files.get(at.file)?.decl(&at.path)
    }

    /// Every declaration with its whole name, `todo.board.done`, in the order of the files and their texts.
    pub(crate) fn decls(&self) -> Vec<(At, String)> {
        let of = |(file, f): (usize, &File)| -> Vec<(At, String)> {
            let whole = |(path, name)| (At { file, path }, format!("{}.{name}", f.module));
            f.decls().into_iter().map(whole).collect()
        };
        self.files.iter().enumerate().flat_map(of).collect()
    }

    /// The whole name of the declaration that is written around byte `at` of a file, the innermost one. What a use of a
    /// kind stands for is written nowhere: there it is the use.
    pub(crate) fn around(&self, path: &Path, at: u32) -> Option<String> {
        let holds =
            |x: &At| self.files[x.file].path == path && self.decl(x).is_some_and(|d| d.span.lo <= at && at < d.span.hi);
        self.decls().into_iter().rfind(|(x, _)| holds(x)).map(|(_, name)| name)
    }

    /// The module or declaration `name` names: by its whole name, else by an end of it, `board.done`, that no other
    /// has. The error lists the ones it could be.
    pub(crate) fn find(&self, name: &str) -> Result<Found, Vec<String>> {
        let modules = self.files.iter().enumerate().map(|(i, f)| (Found::Module(i), f.module.clone()));
        let all: Vec<(Found, String)> =
            modules.chain(self.decls().into_iter().map(|(at, name)| (Found::Decl(at), name))).collect();
        let whole: Vec<_> = all.iter().filter(|(_, n)| n == name).collect();
        let end = format!(".{name}");
        let hits = if whole.is_empty() { all.iter().filter(|(_, n)| n.ends_with(&end)).collect() } else { whole };
        match hits.as_slice() {
            [(found, _)] => Ok(found.clone()),
            many => Err(many.iter().map(|(_, n)| n.clone()).collect()),
        }
    }

    /// The error of a name that [`Tree::find`] does not find.
    pub(crate) fn unknown(&self, name: &str, others: &[String]) -> Diag {
        if others.is_empty() {
            if let Some((of, _)) = name.rsplit_once('.')
                && let Ok(Found::Decl(at)) = self.find(of)
                && let Some(kind) = self.decl(&at).map(|d| d.kind.dotted())
                && !CORE_KINDS.contains(&kind.as_str())
            {
                return error(name, format!("`{name}` is what `{kind} {of}` stands for: change that, or the kind"));
            }
            let modules = self.files.iter().map(|f| f.module.clone());
            let all = self.decls().into_iter().map(|(_, n)| n).chain(modules);
            // As much of a whole name as was asked for: `board.don` is near `board.done`, not near `todo.board.done`.
            let dots = name.matches('.').count();
            let end = |n: String| {
                let from = n.rmatch_indices('.').nth(dots).map_or(0, |(i, _)| i + 1);
                n.get(from..).unwrap_or_default().to_string()
            };
            let ends: Vec<String> = all.map(end).collect();
            let near = nearest(name, ends.iter()).map(|n| format!("; the nearest is `{n}`")).unwrap_or_default();
            let d = error(name, format!("`{name}` names no declaration and no module of this program{near}"));
            return unread(&self.files).fold(d, Diag::with_note);
        }
        error(name, format!("`{name}` is not one name; it could be {}", others.join(", ")))
    }

    /// The text of the declaration that has this whole name.
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        let (at, _) = self.decls().into_iter().find(|(_, n)| n == name)?;
        Some(self.files.get(at.file)?.slice(self.decl(&at)?.span))
    }

    pub(crate) fn name(&self, at: &At) -> String {
        self.decls().into_iter().find(|(a, _)| a == at).map(|(_, name)| name).unwrap_or_default()
    }
}

/// The words of a text, whatever its layout. The `;` or `,` that ends it is not counted: whether it is a part of the
/// thing before it is for the grammar to know.
pub(crate) fn lexemes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = lex_from(FileId(0), text, 0)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Eof)
        .map(|t| match t.kind {
            TokenKind::Punct(p) => p.ascii().to_string(),
            _ => text.get(t.span.lo as usize..t.span.hi as usize).unwrap_or("").to_string(),
        })
        .collect();
    if out.last().is_some_and(|t| t == ";" || t == ",") {
        out.pop();
    }
    out
}
