//! Pass 3: what each `use` binds, and that modules do not `use` in a circle.

use super::Lowerer;
use super::scope::Binding;
use crate::error::IrError;
use crate::ids::*;
use crate::names::NameTarget;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast;

impl Lowerer {
    /// Pass 3: bind every `use` of a module.
    pub(super) fn resolve_uses(&mut self, m: ModuleId, file: &ast::File) {
        for u in &file.uses {
            let dotted = u.path.dotted();
            // A library's contract is a module too: `use raylib;` binds it and the library.
            let library = (u.path.segments.len() == 1).then(|| self.prog.library(&dotted)).flatten();
            let item = if let Some(target) = self.prog.find_module(&dotted).map(|t| t.id) {
                if library.is_some() {
                    self.prog.modules[m.index()].vocabularies.push(dotted.clone());
                }
                let alias = u.path.segments.last().map(|s| s.name.clone()).unwrap_or_default();
                self.record(u.path.span, NameTarget::Module(target));
                UseItem::Module { alias, module: target, span: u.span }
            } else if let Some((target, written, last)) = self.split_decl_path(&u.path) {
                let name = last.name.clone();
                match self.scopes.member(target, &name) {
                    Some(Binding::Decl(d)) => {
                        if let Err(e) = self.check_visible(Binding::Decl(d), u.span) {
                            self.err(e);
                            continue;
                        }
                        self.record(written, NameTarget::Module(target));
                        self.record(last.span, NameTarget::Decl(d));
                        UseItem::Decl { name, decl: d, span: u.span }
                    }
                    _ => {
                        self.err(IrError::error(
                            "E-NAME-UNKNOWN",
                            u.span,
                            format!("module {} declares no {name}", self.prog.module(target).name),
                        ));
                        continue;
                    }
                }
            } else if library.is_some() {
                UseItem::Vocabulary { name: dotted, span: u.span }
            } else {
                self.err(
                    IrError::error(
                        "E-NAME-UNKNOWN",
                        u.span,
                        format!("`use {dotted}` names no module and no library on the search path"),
                    )
                    .with_note(format!(
                        "looked for `{dotted}/vocab.slg` in: {}",
                        super::library::searched(&self.lib_path)
                    )),
                );
                continue;
            };
            let bound = match &item {
                UseItem::Module { alias, module, .. } => Some((alias.clone(), Binding::Module(*module))),
                UseItem::Decl { name, decl, .. } => Some((name.clone(), Binding::Decl(*decl))),
                UseItem::Vocabulary { name, .. } => {
                    self.prog.modules[m.index()].vocabularies.push(name.clone());
                    None
                }
            };
            if let Some((name, b)) = bound
                && self.scopes.imported[m.index()].insert(name.clone(), b).is_some()
            {
                self.err(IrError::error("E-NAME-AMBIG", u.span, format!("{name} is bound by two `use` items")));
            }
            self.prog.modules[m.index()].uses.push(item);
        }
    }

    /// `a.b.c` as the module `a.b`, where the path writes it, and the name `c`.
    fn split_decl_path<'a>(&self, path: &'a ast::Path) -> Option<(ModuleId, Span, &'a ast::Ident)> {
        let (last, init) = path.segments.split_last()?;
        let written = init.first()?.span.to(init.last()?.span);
        let module = init.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
        let m = self.prog.find_module(&module)?;
        Some((m.id, written, last))
    }

    fn module_deps(&self, m: &Module) -> Vec<ModuleId> {
        m.uses
            .iter()
            .filter_map(|u| match u {
                UseItem::Module { module, .. } => Some(*module),
                UseItem::Decl { decl, .. } => Some(self.decl_module(*decl)),
                UseItem::Vocabulary { .. } => None,
            })
            .collect()
    }

    /// `use` has no cycles (`E-USE-CYCLE`).
    pub(super) fn check_use_cycles(&mut self) {
        let n = self.prog.modules.len();
        let deps: Vec<Vec<ModuleId>> = self.prog.modules.iter().map(|m| self.module_deps(m)).collect();
        // 0 unvisited, 1 on the stack, 2 done.
        let mut mark = vec![0u8; n];
        for start in 0..n {
            if mark[start] != 0 {
                continue;
            }
            let mut stack = vec![(start, 0usize)];
            mark[start] = 1;
            while let Some((node, i)) = stack.pop() {
                if let Some(next) = deps[node].get(i).map(|d| d.index()) {
                    stack.push((node, i + 1));
                    if mark[next] == 1 {
                        let name = &self.prog.modules[next].name;
                        let span = self.use_span(node, next);
                        let msg = format!("module {name} is part of a `use` cycle; an event breaks one");
                        match span {
                            Some(s) => self.errors.push(IrError::error("E-USE-CYCLE", s, msg)),
                            None => self.errors.push(IrError::load(msg)),
                        }
                        return;
                    }
                    if mark[next] == 0 {
                        mark[next] = 1;
                        stack.push((next, 0));
                    }
                } else {
                    mark[node] = 2;
                }
            }
        }
    }

    fn use_span(&self, from: usize, to: usize) -> Option<Span> {
        self.prog.modules[from].uses.iter().find_map(|u| match u {
            UseItem::Module { module, span, .. } if module.index() == to => Some(*span),
            UseItem::Decl { decl, span, .. } if self.decl_module(*decl).index() == to => Some(*span),
            _ => None,
        })
    }

    /// `use a.Status;` also binds `Status`'s variants (`Open`, `Done`).
    pub(super) fn import_variants(&mut self) {
        for m in 0..self.prog.modules.len() {
            let types: Vec<(String, TypeId, Span)> = self.prog.modules[m]
                .uses
                .iter()
                .filter_map(|u| match u {
                    UseItem::Decl { name, decl: DeclRef::Type(t), span } => Some((name.clone(), *t, *span)),
                    _ => None,
                })
                .collect();
            for (_, t, span) in types {
                let TypeDef::Sum(vs) = &self.prog.ty(t).def else { continue };
                let names: Vec<String> = vs.iter().map(|v| v.name.clone()).collect();
                for (tag, name) in names.into_iter().enumerate() {
                    let b = Binding::Variant(t, next_id(tag));
                    if let Some(old) = self.scopes.imported[m].insert(name.clone(), b)
                        && old != b
                    {
                        self.err(IrError::error("E-NAME-AMBIG", span, format!("{name} is bound by two `use` items")));
                    }
                }
            }
        }
    }
}
