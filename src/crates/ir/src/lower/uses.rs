//! Pass 3: what each `use` binds, and that modules do not `use` in a circle.

use super::library::Role;
use super::scope::Binding;
use super::{Lowerer, Tree};
use crate::error::IrError;
use crate::ids::*;
use crate::names::NameTarget;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast;
use std::collections::BTreeSet;

impl Lowerer {
    /// Pass 3: bind every `use`. Of the vocabularies first, and of one after those it uses: what a vocabulary offers is of
    /// another, which may have it of a third.
    pub(super) fn resolve_uses(&mut self, trees: &[Tree]) {
        let mut todo: Vec<&Tree> = trees.iter().filter(|t| t.is == Role::Vocabulary).collect();
        while !todo.is_empty() {
            let open: BTreeSet<&str> = todo.iter().filter_map(|t| self.library_of(t)).collect();
            let waits = |t: &&Tree| {
                let used = t.file.uses.iter().filter_map(|u| u.path.segments.first());
                used.map(|s| s.name.as_str()).any(|used| open.contains(used) && self.library_of(t) != Some(used))
            };
            let (later, now): (Vec<&Tree>, Vec<&Tree>) = todo.iter().copied().partition(waits);
            // Those that use each other in a circle are told of it by `check_use_cycles`.
            let (later, now) = if now.is_empty() { (now, later) } else { (later, now) };
            now.into_iter().for_each(|tree| self.bind_uses(tree));
            todo = later;
        }
        trees.iter().filter(|t| t.is != Role::Vocabulary).for_each(|tree| self.bind_uses(tree));
    }

    fn library_of(&self, tree: &Tree) -> Option<&str> {
        self.prog.module(tree.module).library.as_deref()
    }

    fn bind_uses(&mut self, tree: &Tree) {
        for u in &tree.file.uses {
            let done = match tree.is {
                Role::Module => self.use_names(tree.module, u),
                Role::Vocabulary => self.use_words(tree.module, u),
                Role::Pretend => Err(super::library::form(
                    u.span,
                    "a pretend uses nothing: it stands for its own library's handlers",
                )),
            };
            done.unwrap_or_else(|e| self.err(e));
        }
    }

    /// `use lib;` in a vocabulary: its words. `use lib.out;` offers a word of it to whoever uses this one: a handler, a
    /// note, a kind, and all that go by that name.
    fn use_words(&mut self, m: ModuleId, u: &ast::Use) -> Result<(), IrError> {
        let segments: Vec<&str> = u.path.segments.iter().map(|s| s.name.as_str()).collect();
        let (library, word) = match segments.as_slice() {
            [library] => (*library, None),
            [library, word] => (*library, Some(*word)),
            _ => {
                let what = "a vocabulary uses a library, `use cli;`, or offers a word of it: `use cli.out;`";
                return Err(super::library::form(u.span, what));
            }
        };
        let Some(found) = self.prog.library(library).map(|l| l.module) else { return Err(self.no_such(u)) };
        self.needs.entry(m).or_default().push((found, u.span));
        let Some(word) = word else {
            self.prog.modules[m.index()].vocabularies.push(library.to_string());
            return Ok(());
        };
        let of = self.words_called(found, word);
        if of.is_empty() {
            let what = format!("library `{library}` has no word `{word}`: no handler, no note and no kind");
            return Err(IrError::error("E-NAME-UNKNOWN", u.span, what));
        }
        self.prog.modules[m.index()].words.offers.extend(of);
        Ok(())
    }

    /// The handlers, notes and kinds that `m` gives under this name.
    fn words_called(&self, m: ModuleId, name: &str) -> Vec<DeclRef> {
        let words = &self.prog.module(m).words;
        let all = words.offered().map(DeclRef::Handler).chain(words.offered_notes().map(DeclRef::Note));
        let all = all.chain(words.offered_kinds().map(DeclRef::Kind));
        all.filter(|w| self.prog.info(*w).name == name).collect()
    }

    fn use_names(&mut self, m: ModuleId, u: &ast::Use) -> Result<(), IrError> {
        let dotted = u.path.dotted();
        // A library's contract is a module too: `use raylib;` binds it and the library.
        let library = self.prog.library(&dotted).map(|l| l.module);
        let (item, needs) = if let Some(target) = self.prog.find_module(&dotted).map(|t| t.id) {
            let alias = u.path.segments.last().map(|s| s.name.clone()).unwrap_or_default();
            self.record(u.path.span, NameTarget::Module(target));
            (UseItem::Module { alias, module: target, span: u.span }, target)
        } else if let Some(library) = library {
            (UseItem::Vocabulary { name: dotted.clone(), span: u.span }, library)
        } else if let Some((target, written, last)) = self.split_decl_path(&u.path) {
            let name = last.name.clone();
            let words = self.words_called(target, &name).into_iter();
            // A module's handler is a name of its scope.
            let words: Vec<DeclRef> = words.filter(|w| !matches!(w, DeclRef::Handler(_))).collect();
            let named = match self.scopes.member(target, &name) {
                Some(Binding::Decl(d)) => Some(d),
                _ => None,
            };
            let all: Vec<DeclRef> = words.iter().copied().chain(named).collect();
            let d = match (named, all.as_slice()) {
                (Some(d), [_]) => {
                    self.check_visible(Binding::Decl(d), u.span)?;
                    d
                }
                (None, [word]) => *word,
                (_, [one, other, ..]) => {
                    let (module, one, two) =
                        (&self.prog.module(target).name, self.prog.kind_of(*one), self.prog.kind_of(*other));
                    let what = format!("`{name}` is a {one} and a {two} of {module}: `use {module};` has both");
                    return Err(IrError::error("E-NAME-AMBIG", u.span, what));
                }
                (_, []) => {
                    let what = format!("module {} declares no {name}", self.prog.module(target).name);
                    return Err(IrError::error("E-NAME-UNKNOWN", u.span, what));
                }
            };
            self.record(written, NameTarget::Module(target));
            self.record(last.span, NameTarget::Decl(d));
            (UseItem::Decl { name, decl: d, span: u.span }, target)
        } else {
            return Err(self.no_such(u));
        };
        self.needs.entry(m).or_default().push((needs, u.span));
        if library.is_some() {
            self.prog.modules[m.index()].vocabularies.push(dotted);
        }
        let bound = match &item {
            UseItem::Module { alias, module, .. } => Some((alias.clone(), Binding::Module(*module))),
            // A note goes by its own names, and is found by this item.
            UseItem::Decl { decl: DeclRef::Note(_) | DeclRef::Kind(_), .. } | UseItem::Vocabulary { .. } => None,
            UseItem::Decl { name, decl, .. } => Some((name.clone(), Binding::Decl(*decl))),
        };
        self.prog.modules[m.index()].uses.push(item);
        match bound {
            Some((name, _)) if self.scopes.imported[m.index()].contains_key(&name) => Err(twice(u.span, &name)),
            Some((name, b)) => {
                self.scopes.imported[m.index()].insert(name, b);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// `name` means `b` in `m` too, by a `use` of what it belongs to.
    fn import(&mut self, m: ModuleId, name: String, b: Binding, span: Span) {
        if self.scopes.imported[m.index()].insert(name.clone(), b).is_some_and(|old| old != b) {
            self.err(twice(span, &name));
        }
    }

    fn no_such(&self, u: &ast::Use) -> IrError {
        let name = &u.path.segments[0].name;
        let what = format!("`use {}` names no module and no library on the search path", u.path.dotted());
        let places = self.lib_path.places();
        IrError::error("E-NAME-UNKNOWN", u.span, what).with_note(format!("looked for `{name}/` in: {places}"))
    }

    /// `a.b.c` as the module `a.b`, where the path writes it, and the name `c`.
    fn split_decl_path<'a>(&self, path: &'a ast::Path) -> Option<(ModuleId, Span, &'a ast::Ident)> {
        let (last, init) = path.segments.split_last()?;
        let written = init.first()?.span.to(init.last()?.span);
        let module = init.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
        let named = self.prog.find_module(&module).map(|m| m.id);
        let m = named.or_else(|| self.prog.library(&module).map(|l| l.module))?;
        Some((m, written, last))
    }

    /// `use` has no cycles (`E-USE-CYCLE`), of libraries neither.
    pub(super) fn check_use_cycles(&mut self) {
        let mut done: BTreeSet<ModuleId> = BTreeSet::new();
        for start in self.prog.modules.iter().map(|m| m.id).collect::<Vec<_>>() {
            // Each module on the way here, with how many of its `use` items were followed.
            let mut way = if done.contains(&start) { Vec::new() } else { vec![(start, 0)] };
            while let Some((m, followed)) = way.pop() {
                let Some((next, span)) = self.needs.get(&m).and_then(|needs| needs.get(followed)).copied() else {
                    done.insert(m);
                    continue;
                };
                way.push((m, followed + 1));
                if let Some(from) = way.iter().position(|(on, _)| *on == next) {
                    let circle = way[from..].iter().map(|(on, _)| *on).chain([next]);
                    let names: Vec<&str> = circle.map(|m| self.prog.module(m).name.as_str()).collect();
                    let what = format!("`use` goes in a circle, {}; an event breaks one", names.join(" -> "));
                    return self.err(IrError::error("E-USE-CYCLE", span, what));
                }
                if !done.contains(&next) {
                    way.push((next, 0));
                }
            }
        }
    }

    /// `use a.Status;` also binds the variants of `Status`, `Open` and `Done`, and `use web;` each `pub` type and
    /// function of its vocabulary.
    pub(super) fn import_variants(&mut self) {
        for m in self.prog.modules.iter().map(|m| m.id).collect::<Vec<_>>() {
            let mut types: Vec<(TypeId, Span)> = Vec::new();
            for u in self.prog.module(m).uses.clone() {
                let (library, span) = match u {
                    UseItem::Decl { decl, span, .. } => {
                        types.extend(if let DeclRef::Type(t) = decl { Some((t, span)) } else { None });
                        continue;
                    }
                    UseItem::Module { module, span, .. } => (Some(module), span),
                    UseItem::Vocabulary { name, span } => (self.prog.library(&name).map(|l| l.module), span),
                };
                for d in library.map(|l| self.prog.module(l).words.decls.clone()).into_iter().flatten() {
                    let info = self.prog.info(d);
                    if info.is_pub {
                        let name = info.name.clone();
                        self.import(m, name, Binding::Decl(d), span);
                        types.extend(if let DeclRef::Type(t) = d { Some((t, span)) } else { None });
                    }
                }
            }
            for (t, span) in types {
                let TypeDef::Sum(variants) = &self.prog.ty(t).def else { continue };
                let names: Vec<String> = variants.iter().map(|v| v.name.clone()).collect();
                for (tag, name) in names.into_iter().enumerate() {
                    self.import(m, name, Binding::Variant(t, next_id(tag)), span);
                }
            }
        }
    }
}

fn twice(span: Span, name: &str) -> IrError {
    IrError::error("E-NAME-AMBIG", span, format!("{name} is bound by two `use` items"))
}
