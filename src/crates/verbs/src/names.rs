//! What a word of a program means, everywhere it stands, and its change to another word: for whoever points at a place
//! in a text and not at a name.

use crate::edit::rename::{slots, words};
use crate::edit::{Accepted, Refused, accepted, give};
use crate::members::{expressions, expressions_of, statements_of};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_ir::{DeclRef, Expr, ExprKind, NameTarget, Program, Stmt};
use spec_lang_syntax::{FileId, Span};
use spec_lang_types::{Offer, infer, members_of};
use std::borrow::Borrow;

pub use crate::edit::rename::Named;
pub use crate::members::Slot;

/// What the word at byte `offset` of a file means, and the word. The words that have an entry in `Program::names`, and
/// the fields and parameters that only a type or a call tells.
pub fn at(p: &Program, file: FileId, offset: u32) -> Option<(Named, Span)> {
    if let Some(name) = p.name_at(file, offset) {
        return Some((of(p, name.to), name.span));
    }
    let word = word_at(p, file, offset)?;
    let all = p.own().flat_map(|d| slots(p, d));
    let mut alike = all.filter(|(_, declared, _)| p.snippet(*declared) == p.snippet(word));
    alike.find_map(|(slot, declared, _)| {
        let what = named(slot, declared);
        (declared == word || words(p, what).is_ok_and(|all| all.contains(&word))).then_some((what, word))
    })
}

/// A parameter is a local in its body, and more than that outside.
fn of(p: &Program, to: NameTarget) -> Named {
    let NameTarget::Local(bound) = to else { return Named::Name(to) };
    let slot = around(p, bound).into_iter().flat_map(|d| slots(p, d)).find(|(_, declared, _)| *declared == bound);
    slot.map_or(Named::Name(to), |(slot, declared, _)| named(slot, declared))
}

fn named(slot: Slot, declared: Span) -> Named {
    match slot {
        Slot::Param(..) => Named::Param(slot, declared),
        Slot::Field(..) | Slot::VariantField(..) => Named::Field(slot, declared),
    }
}

fn holds(outer: Span, inner: Span) -> bool {
    outer.file == inner.file && outer.lo <= inner.lo && inner.hi <= outer.hi
}

/// The declarations written around `place`, the innermost first: a member before its type. A use of a kind is all that it
/// stands for.
pub fn around(p: &Program, place: Span) -> Vec<DeclRef> {
    let mut all: Vec<DeclRef> = p.own().filter(|d| holds(p.info(*d).span, place)).collect();
    all.sort_by_key(|d| p.info(*d).span.hi - p.info(*d).span.lo);
    all
}

/// The declarations that a file of the program writes.
pub fn written_in(p: &Program, file: FileId) -> impl Iterator<Item = DeclRef> {
    p.own().filter(move |d| p.info(*d).span.file == file)
}

/// The expressions that a file writes: what a use of a kind stands for is written elsewhere.
pub fn expressions_in(p: &Program, file: FileId) -> impl Iterator<Item = &Expr> {
    written_in(p, file).flat_map(|d| expressions_of(p, d)).filter(move |e| e.span.file == file)
}

/// The statements that a file writes.
pub fn statements_in(p: &Program, file: FileId) -> impl Iterator<Item = &Stmt> {
    written_in(p, file).flat_map(|d| statements_of(p, d)).filter(move |s| s.span.file == file)
}

/// The parameters and fields that a file declares, each by its word.
pub fn slots_in(p: &Program, file: FileId) -> impl Iterator<Item = (Slot, Span)> {
    written_in(p, file).flat_map(|d| slots(p, d)).map(|(slot, word, _)| (slot, word))
}

/// The word that byte `offset` is in, or right behind.
fn word_at(p: &Program, file: FileId, offset: u32) -> Option<Span> {
    let text = &p.sources.get(file)?.text;
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let (before, after) = text.split_at_checked(offset as usize)?;
    let head: usize = before.chars().rev().take_while(|c| is_word(*c)).map(char::len_utf8).sum();
    let tail: usize = after.chars().take_while(|c| is_word(*c)).map(char::len_utf8).sum();
    let span = |lo: usize, hi: usize| Some(Span::new(file, u32::try_from(lo).ok()?, u32::try_from(hi).ok()?));
    if head + tail == 0 { None } else { span(before.len() - head, before.len() + tail) }
}

/// The type of what stands at byte `offset`, as source writes it, and that expression: the smallest one that ends with
/// the word there. A program with mistakes has the types of the rest.
pub fn type_at(p: &Program, file: FileId, offset: u32) -> Option<(String, Span)> {
    let word = word_at(p, file, offset)?;
    type_of(p, |e| e.file == file && e.lo <= word.lo && word.hi <= e.hi)
}

/// The type of the local or parameter that `bound` declares: that of a word which reads it.
pub fn type_of_local(p: &Program, bound: Span) -> Option<String> {
    let reads = p.names.iter().filter(|n| n.to == NameTarget::Local(bound) && n.span != bound);
    let reads: Vec<Span> = reads.map(|n| n.span).collect();
    type_of(p, |e| reads.contains(&e)).map(|(ty, _)| ty)
}

fn type_of(p: &Program, is_meant: impl Fn(Span) -> bool) -> Option<(String, Span)> {
    let (typed, _) = infer(p);
    let around = expressions(p).into_iter().filter(|e| is_meant(e.span));
    let known = around.filter_map(|e| Some((typed.ty(e)?.text(p), e.span)));
    known.min_by_key(|(_, span)| span.hi - span.lo)
}

/// What can stand in the place of the member `word`, which the type before its dot need not have.
pub fn members_in_place_of(p: &Program, word: &str) -> Vec<Offer> {
    let (typed, _) = infer(p);
    let before = expressions(p).into_iter().find_map(|e| match &e.kind {
        ExprKind::Prop { recv, name } | ExprKind::Method { recv, name, .. } if name == word => typed.ty(recv),
        _ => None,
    });
    before.map(|t| members_of(p, t)).unwrap_or_default()
}

/// The word that declares it; a module has the start of its file. `None` for what no text of the program declares.
pub fn declared(p: &Program, what: Named) -> Option<Span> {
    let to = match what {
        Named::Param(_, declared) | Named::Field(_, declared) => return Some(declared),
        Named::Name(to) => to,
    };
    match to {
        NameTarget::Decl(d) => Some(p.info(d)).filter(|info| !p.is_core(info)).map(|info| info.name_span),
        NameTarget::Local(bound) => Some(bound),
        NameTarget::Variant(t, _) => {
            let own = Some(p.info(DeclRef::Type(t))).filter(|info| !p.is_core(info))?.span;
            p.names.iter().find(|n| n.to == to && holds(own, n.span)).map(|n| n.span)
        }
        NameTarget::Module(m) => {
            let module = p.module(m);
            let tree = module.ast.as_ref().filter(|_| !module.path.is_empty())?;
            Some(Span::new(tree.span.file, 0, 0))
        }
        NameTarget::Op(_) => None,
    }
}

/// Every word that means it, the declaring one too.
pub fn uses(p: &Program, what: Named) -> Result<Vec<Span>, String> {
    words(p, what)
}

/// The project when what stands at byte `offset` of a file of `loaded` is called `to`, everywhere: the rename of
/// [`crate::edit`], which refuses a name that some word would then mean by mistake.
pub fn rename(
    project: &Project,
    unwritten: &Overlay,
    loaded: &Loaded,
    what: Named,
    to: &str,
    store: &Store,
) -> Result<Accepted, Refused> {
    let p: &Program = loaded.program.borrow();
    let place = declared(p, what).and_then(|word| Some((project.path_of(&p.sources.get(word.file)?.path)?, word.lo)));
    accepted(project, unwritten, give(project, unwritten, loaded, what, place, to)?, store)
}
