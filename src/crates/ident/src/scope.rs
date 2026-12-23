//! What a word could mean in a module, for a word nobody recorded.

use spec_lang_ir::*;
use std::collections::BTreeMap;

/// One thing a word of a module may stand for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meaning<'p> {
    Decl(DeclRef),
    Variant(TypeId, &'p str),
    Module(ModuleId),
    /// Something this library gives a module that uses it: itself, a note, a trigger, a handler.
    Library(&'p str),
}

/// Every word that means something in one module, whether or not it may be used there.
#[derive(Debug, Default)]
pub(crate) struct Scope<'p>(BTreeMap<&'p str, Vec<Meaning<'p>>>);

impl<'p> Scope<'p> {
    pub(crate) fn of(p: &'p Program, m: &'p Module) -> Self {
        let mut scope = Scope::default();
        m.decls.iter().for_each(|d| scope.declaration(p, *d));
        for u in &m.uses {
            match u {
                UseItem::Module { alias, module, .. } => {
                    scope.add(alias, Meaning::Module(*module));
                    let words = p.module(*module).decls.iter().filter(|d| p.comes_through(**d, u));
                    words.for_each(|d| scope.declaration(p, *d));
                }
                UseItem::Decl { decl, .. } => scope.declaration(p, *decl),
                UseItem::Vocabulary { .. } => {}
            }
        }
        for lib in m.vocabularies.iter().filter_map(|name| p.library(name)) {
            scope.add(&lib.name, Meaning::Library(&lib.name));
            let notes = p.words(lib).offered_notes().map(|n| &p.note(n).info);
            let words = notes.chain(p.library_handlers(lib).map(|h| &p.handler(h).info));
            words.for_each(|w| scope.add(&w.name, Meaning::Library(p.declared_by(w))));
            for d in &p.words(lib).decls {
                let own = |name| Meaning::Library(p.declared_by(name));
                scope.add(&p.info(*d).name, own(p.info(*d)));
                if let DeclRef::Type(t) = d
                    && let TypeDef::Sum(variants) = &p.ty(*t).def
                {
                    variants.iter().for_each(|v| scope.add(&v.name, own(p.info(*d))));
                }
            }
        }
        scope
    }

    /// A declaration by its name, and the variants a sum brings with it.
    fn declaration(&mut self, p: &'p Program, d: DeclRef) {
        self.add(&p.info(d).name, Meaning::Decl(d));
        if let DeclRef::Type(t) = d
            && let TypeDef::Sum(variants) = &p.ty(t).def
        {
            variants.iter().for_each(|v| self.add(&v.name, Meaning::Variant(t, &v.name)));
        }
    }

    fn add(&mut self, word: &'p str, meaning: Meaning<'p>) {
        self.0.entry(word).or_default().push(meaning);
    }

    pub(crate) fn meanings(&self, word: &str) -> &[Meaning<'p>] {
        self.0.get(word).map_or(&[], Vec::as_slice)
    }
}
