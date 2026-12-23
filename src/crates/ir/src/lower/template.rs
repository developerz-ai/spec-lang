//! What the words of a template mean, for whoever renames, jumps or counts what is used. A use of the kind says nothing
//! of them: its template may have none, or many, and `this` is another declaration in each.

use super::{Lowerer, Tree, walk};
use crate::ids::*;
use crate::lower::scope::Binding;
use crate::lower::text::holes;
use crate::names::NameTarget;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};
use spec_lang_syntax::parse_expr;
use std::collections::BTreeSet;

impl Lowerer {
    /// The words of the templates that `tree` declares. What is of the use stays without a meaning: `this`, its data and
    /// body, the arguments of a note, and what the template binds itself.
    pub(super) fn read_templates(&mut self, tree: &Tree) {
        for decl in &tree.file.decls {
            let of_all: &[&str] = match decl.kind.dotted().as_str() {
                "kind" => &["this", "body"],
                "note" => &["this", "body", "data"],
                _ => continue,
            };
            let Tail::Children(children) = &decl.tail else { continue };
            let own = decl.params.iter().flatten().map(|p| p.name.name.as_str());
            let own = own.chain(decl.generics.iter().flatten().map(|g| g.name.name.as_str()));
            let of_use: Vec<&str> = of_all.iter().copied().chain(own).collect();
            for n in &decl.notes {
                let word = self.word_note(tree.module, &n.path.dotted(), n.path.span);
                if matches!(word, Ok(Some(note)) if self.is_asked_of_uses(note)) {
                    let args = n.args.iter().flatten();
                    args.for_each(|a| {
                        walk::expr(&a.value, &mut |e| self.word_of_template(tree.module, decl, &of_use, e))
                    });
                }
            }
            for child in children {
                let word = child.kind.dotted();
                if let Some(kind) = self.kinds_near(tree.module).find(|k| self.prog.kind(*k).info.name == word) {
                    self.record(child.kind.span, NameTarget::Decl(DeclRef::Kind(kind)));
                }
                let of_params = child.params.iter().flatten().flat_map(|p| &p.notes);
                for n in child.notes.iter().chain(of_params) {
                    // An unknown one is told where the kind is used.
                    let _ = self.word_note(tree.module, &n.path.dotted(), n.path.span);
                }
                walk::decl(child, &mut |e| self.word_of_template(tree.module, decl, &of_use, e));
                let mut asks = BTreeSet::new();
                walk::decl(child, &mut |e| asks.extend(self.asked(tree.module, e)));
                self.prog.modules[tree.module.index()].words.asks.extend(asks);
            }
        }
    }

    fn word_of_template(&self, m: ModuleId, kind: &ast::Decl, of_use: &[&str], e: &ast::Expr) {
        match &e.kind {
            AK::Name(name) if !of_use.contains(&name.as_str()) => {
                // Nothing shadows: a name of the module is never one that the template binds.
                if let Some(note) = self.note_of_kind(m, name, &kind.name.name) {
                    self.record(e.span, NameTarget::Decl(DeclRef::Note(note)));
                } else if let Ok(b) = self.lookup(m, name, e.span) {
                    self.record(e.span, b.into());
                }
            }
            AK::Field(of, member) => {
                let Some(of) = of.as_name().filter(|n| !of_use.contains(n)) else { return };
                if let Ok(Binding::Module(module)) = self.lookup(m, of, e.span)
                    && let Some(b) = self.scopes.member(module, &member.name)
                {
                    self.record(member.span, b.into());
                }
            }
            AK::Text(t) => {
                let Some(file) = self.prog.sources.get(t.span.file) else { return };
                let at = t.raw_offset as usize;
                for hole in holes(&t.raw) {
                    if let Ok(inside) = parse_expr(t.span.file, &file.text, at + hole.start, at + hole.end) {
                        walk::expr(&inside, &mut |e| self.word_of_template(m, kind, of_use, e));
                    }
                }
            }
            _ => {}
        }
    }

    /// The modules that have the function which `e` calls, one that only a template does.
    fn asked(&self, m: ModuleId, e: &ast::Expr) -> Vec<ModuleId> {
        let AK::Call(callee, _) = &e.kind else { return Vec::new() };
        let has =
            |m: &ModuleId| self.prog.module(*m).words.of_templates.iter().any(|f| Some(f.as_str()) == callee.as_name());
        self.word_modules(m).into_iter().filter(has).collect()
    }

    /// The note that a template of `kind` calls `name`: one that may stand on a use.
    fn note_of_kind(&self, m: ModuleId, name: &str, kind: &str) -> Option<NoteId> {
        let mut near = self.word_modules(m).into_iter().flat_map(|m| self.prog.module(m).words.offered_notes());
        near.find(|n| {
            let note = self.prog.note(*n);
            note.info.name == name && note.allows.iter().any(|k| k == kind)
        })
    }
}
