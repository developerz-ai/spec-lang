//! What a word of a program means, everywhere it stands, and its change to another word: for whoever points at a place
//! in a text and not at a name.

use crate::edit::rename::{slots, words};
use crate::edit::{Refused, give};
use crate::members::Slot;
use crate::{Loaded, Overlay, Project};
use spec_lang_ir::{DeclRef, NameTarget, Program};
use spec_lang_syntax::{FileId, Span};
use std::borrow::Borrow;

pub use crate::edit::rename::Named;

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
    let holder = p.own().find(|d| holds(p.info(*d).span, bound));
    let slot = holder.into_iter().flat_map(|d| slots(p, d)).find(|(_, declared, _)| *declared == bound);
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

/// The texts of the project when what stands at byte `offset` of a file of `loaded` is called `to`, everywhere: the
/// rename of [`crate::edit`], which refuses a name that some word would then mean by mistake.
pub fn rename(
    project: &Project,
    unwritten: &Overlay,
    loaded: &Loaded,
    what: Named,
    to: &str,
) -> Result<Overlay, Refused> {
    let p: &Program = loaded.program.borrow();
    let holder = declared(p, what).and_then(|at| p.own().find(|d| holds(p.info(*d).span, at)));
    let name = holder.map(|d| p.qualified(p.info(d))).unwrap_or_default();
    give(project, unwritten, loaded, what, &name, to)
}
