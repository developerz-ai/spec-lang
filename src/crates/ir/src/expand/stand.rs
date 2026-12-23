//! What one declaration stands for in the end. A use of a kind is the children of the kind's template; a declaration with a
//! note that has children is itself and those; and each of these may be a use of a kind or have such a note again, of a
//! library that its own library uses. A kind and a note with children are for those who `use` their module, and `use` has no
//! cycle, so this ends.

use super::fold::{Opening, declares_twice};
use super::template::Template;
use super::{CORE_KINDS, Words, unknown};
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::cx::R;
use crate::lower::library::form;
use crate::native::Native;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{Decl, Expr, ExprKind, Ident};

/// More than any use of a word is for: kinds that hold two of another, twenty deep, are a million declarations.
const MOST: usize = 4096;

/// One declaration of those that a use stands for.
#[derive(Debug)]
pub(crate) struct Piece {
    /// `status`; empty for what is called as the use is.
    pub(crate) role: String,
    /// The word whose template has it: `error`, `@retain`. Empty for a declaration that the program wrote itself.
    pub(crate) word: String,
    pub(crate) decl: Decl,
}

/// A use of a kind: the one that the program wrote, or one inside the template of another word.
#[derive(Debug)]
pub(crate) struct UseOfKind {
    /// The module it is written in.
    pub(crate) module: ModuleId,
    pub(crate) decl: Decl,
    /// Which of its notes the kind reads, by their places.
    pub(crate) read: Vec<usize>,
    /// How many of its notes, the first ones, the program wrote. The others came of templates.
    pub(crate) own: usize,
}

/// What a declaration of a file came to.
#[derive(Debug, Default)]
pub(super) struct Stood {
    pub(super) pieces: Vec<Piece>,
    /// Of a use of a kind: who declares that.
    pub(super) kind: Option<ModuleId>,
    /// The uses of kinds, each before those inside it.
    pub(super) uses: Vec<UseOfKind>,
    pub(super) natives: Vec<(Span, Native)>,
}

pub(super) struct Standing<'w, 't> {
    words: &'w Words<'t>,
    /// The words whose templates are being opened, the innermost last.
    within: Vec<(ModuleId, &'t str)>,
    /// How many declarations and notes came of templates.
    made: usize,
    out: Stood,
}

impl<'w, 't> Standing<'w, 't> {
    /// What `decl`, in module `m`, stands for; `None` when that is itself, or when its kind is none.
    pub(super) fn of(words: &'w Words<'t>, m: ModuleId, decl: &Decl) -> R<Option<Stood>> {
        let mut standing = Standing { words, within: Vec::new(), made: 0, out: Stood::default() };
        let this = Expr::new(ExprKind::Name(decl.name.name.clone()), decl.name.span);
        let is_itself = if CORE_KINDS.contains(&decl.kind.dotted().as_str()) {
            decl.notes.iter().all(|n| matches!(words.template_of(m, n, decl), Ok(None)))
        } else {
            words.kind(m, &decl.kind.dotted(), decl.kind.span)?.is_none()
        };
        if is_itself {
            return Ok(None);
        }
        standing.settle(m, Piece { role: String::new(), word: String::new(), decl: decl.clone() }, &this)?;
        Ok(Some(standing.out))
    }

    /// The children of the kind of `decl`, behind `role`, and who declares that kind.
    fn use_of_kind(&mut self, m: ModuleId, decl: &Decl, this: &Expr, role: &str) -> R<Option<(ModuleId, Vec<usize>)>> {
        let kind = decl.kind.dotted();
        let words = self.words;
        let Some(template) = words.kind(m, &kind, decl.kind.span)? else { return Ok(None) };
        template.fits(decl)?;
        self.enter(template, decl.kind.span)?;
        let opened = Opening::of_kind(words, template, m, decl, this).parts()?;
        self.out.natives.extend(opened.natives);
        for (part, at, d) in opened.parts {
            let (this, role) = (named(this, &part, at), joined(role, &part));
            let piece = Piece { role, word: kind.clone(), decl: d };
            // What the toolchain opens is what it declares: no word of a library is left in it.
            if template.made.is_some() { self.push(piece)? } else { self.settle(template.module, piece, &this)? }
        }
        self.within.pop();
        Ok(Some((template.module, opened.read)))
    }

    /// `piece`, written in a file of `m` or in the use, with what it stands for itself.
    fn settle(&mut self, m: ModuleId, mut piece: Piece, this: &Expr) -> R<()> {
        self.count(piece.decl.name.span)?;
        let written = piece.decl.notes.len();
        let mut more = Vec::new();
        let mut at = 0;
        // A child `rule this;` of a note brings notes of its own, which are read like the others.
        while let Some(n) = piece.decl.notes.get(at).cloned() {
            at += 1;
            let home = self.words.home(n.span).unwrap_or(m);
            let Some(template) = self.words.template_of(home, &n, &piece.decl)? else { continue };
            self.enter(template, n.path.span)?;
            let opened = Opening::of_note(self.words, template, home, &piece.decl, this, &n)?.parts()?;
            self.out.natives.extend(opened.natives);
            for (part, at, d) in opened.parts {
                if part.is_empty() {
                    self.count(n.span)?;
                    piece.decl.notes.extend(d.notes);
                    continue;
                }
                more.push((template, n.clone(), part, at, d));
            }
            self.within.pop();
        }
        let role = piece.role.clone();
        if CORE_KINDS.contains(&piece.decl.kind.dotted().as_str()) {
            self.push(piece)?;
        } else {
            let at = self.out.uses.len();
            let Some((by, read)) = self.use_of_kind(m, &piece.decl, this, &role)? else {
                return Err(unknown(&piece.decl));
            };
            let own = if self.within.is_empty() { written } else { 0 };
            if self.within.is_empty() {
                self.out.kind = Some(by);
            }
            self.out.uses.insert(at, UseOfKind { module: m, decl: piece.decl, read, own });
        }
        for (template, n, part, at, d) in more {
            self.enter(template, n.path.span)?;
            let word = format!("@{}", n.path.dotted());
            let (this, role) = (named(this, &part, at), joined(&role, &part));
            self.settle(template.module, Piece { role, word, decl: d }, &this)?;
            self.within.pop();
        }
        Ok(())
    }

    fn push(&mut self, piece: Piece) -> R<()> {
        let one = self.out.pieces.iter().find(|p| p.role == piece.role && declares_twice(&p.decl, &piece.decl));
        if let Some(one) = one {
            let (name, a, b) = (&piece.decl.name, &one.word, &piece.word);
            let what = format!("`{}` is a part that both `{a}` and `{b}` give this use", name.name);
            return Err(IrError::error("E-NAME-AMBIG", name.span, what));
        }
        self.out.pieces.push(piece);
        Ok(())
    }

    fn enter(&mut self, word: &Template<'t>, at: Span) -> R<()> {
        let word = (word.module, word.name());
        if self.within.contains(&word) {
            return Err(form(at, format!("`{}` stands in its own template", word.1)));
        }
        self.within.push(word);
        Ok(())
    }

    fn count(&mut self, at: Span) -> R<()> {
        self.made += 1;
        if self.made > MOST {
            return Err(form(at, format!("this use stands for more than {MOST} declarations")));
        }
        Ok(())
    }
}

/// `inner.limit`.
fn joined(role: &str, part: &str) -> String {
    match (role, part) {
        ("", one) | (one, "") => one.to_string(),
        (role, part) => format!("{role}.{part}"),
    }
}

/// How the part of `this` with that role is written: `seats.up`. The word is one of the template, at `at`.
fn named(this: &Expr, part: &str, at: Span) -> Expr {
    if part.is_empty() {
        return this.clone();
    }
    let name = Ident { name: part.to_string(), span: at };
    Expr::new(ExprKind::Field(Box::new(this.clone()), name), this.span)
}
