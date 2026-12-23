//! The files of a library that are no module of their own: `vocab.slg`, its words, and `pretend.slg`, what its handlers
//! do in a test. Each declaration in them is lowered as one of a program is ([`crate::lower::decl`]); here is only what
//! may stand in which file, and the app shape, which a program has none of.

use super::LibSource;
use crate::error::IrError;
use crate::expand::CORE_KINDS;
use crate::ids::*;
use crate::library::Library;
use crate::lower::cx::R;
use crate::lower::note::clauses;
use crate::lower::{Entry, Lowerer, Tree};
use crate::names::NameTarget;
use crate::native::{CheckOp, ExpandOp, Native};
use crate::program::*;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};
use spec_lang_syntax::{SourceMap, Span};
use std::sync::Arc;

/// A word declared in a form the language does not have, by a library or a program.
pub(crate) fn form(span: Span, msg: impl Into<String>) -> IrError {
    IrError::error("E-LIB-FORM", span, msg)
}

impl Lowerer {
    /// Give each library its module: that of its contract, or a new one for its words alone. The trees of the words,
    /// each with the module it is of.
    pub(crate) fn library_modules(&mut self, sources: Vec<LibSource>) -> Vec<Tree> {
        let mut trees = Vec::new();
        for LibSource { name, from, vocab, pretend, contract, hash } in sources {
            let contract = contract.and_then(|c| self.prog.find_module(&c)).map(|m| m.id);
            let module = contract.unwrap_or_else(|| {
                let id = ModuleId(next_id(self.prog.modules.len()));
                self.prog.modules.push(Module::new(id, name.clone(), String::new(), None));
                id
            });
            self.prog.modules[module.index()].library = Some(name.clone());
            self.prog.libraries.push(Library { name, from, hash, module });
            for (file, is) in [(vocab, Role::Vocabulary), (pretend, Role::Pretend)] {
                trees.extend(file.map(|file| Tree::new(module, Arc::new(file), is)));
            }
        }
        trees
    }

    /// Pass 2 for a file of words.
    pub(crate) fn declare_words<'t>(&mut self, tree: &'t Tree) -> Vec<Entry<'t>> {
        let mut out = Vec::new();
        for decl in &tree.file.decls {
            let shape = decl.kind.dotted() == "app" && tree.is == Role::Vocabulary;
            if let Err(e) = tree.is.holds(decl) {
                self.err(e);
            } else if shape {
                self.declare_shape(tree.module, decl).unwrap_or_else(|e| self.err(e));
            } else if decl.kind.dotted() == "fn" && of_a_template(decl) {
                match template_fn(&self.prog.sources, decl) {
                    Ok(()) => self.prog.modules[tree.module.index()].words.of_templates.push(decl.name.name.clone()),
                    Err(e) => self.err(e),
                }
            } else if let ("type", Tail::Children(_)) = (decl.kind.dotted().as_str(), &decl.tail) {
                self.err(IrError::unsupported(decl.span, "a type with nested declarations in a file of words"));
            } else if let Some(d) = self.declare_in(tree.module, decl, None) {
                if let DeclRef::Type(_) | DeclRef::Fn(_) = d {
                    self.prog.modules[tree.module.index()].words.decls.push(d);
                }
                out.push(Entry { d, decl, of_use: None });
            }
        }
        out
    }

    fn declare_shape(&mut self, m: ModuleId, d: &ast::Decl) -> R<()> {
        if self.prog.module(m).words.app.is_some() {
            return Err(form(d.name.span, "a library declares at most one app shape"));
        }
        let library = self.prog.module(m).name.clone();
        let params = d.params.iter().flatten().map(|p| self.shape_param(p)).collect::<R<_>>()?;
        self.prog.modules[m.index()].words.app = Some(AppShape { library, name: d.name.name.clone(), params });
        Ok(())
    }

    /// `start: rule`, `@on(tick) tick: rule`, `http: [rule, fn] = []`.
    fn shape_param(&self, p: &ast::Param) -> R<ShapeParam> {
        let bad = |span| {
            form(span, "an app shape's parameter names a kind, or a list of kinds: `start: rule`, `pages: [fn]`")
        };
        let one = |e: &ast::Expr| match e.as_name() {
            Some(k @ ("rule" | "fn")) => Ok(k.to_string()),
            // The kinds the card has, of which no program has a declaration yet.
            Some("task") => Err(IrError::unsupported(e.span, "a task in an app")),
            // A word: `check_shape` says whether the library has it.
            Some(k) if !CORE_KINDS.contains(&k) => Ok(k.to_string()),
            _ => Err(bad(e.span)),
        };
        let (kinds, many) = match p.ty.as_ref().map(|t| &t.kind) {
            Some(AK::List(items)) if !items.is_empty() && items.iter().all(|a| a.name.is_none()) => {
                (items.iter().map(|a| one(&a.value)).collect::<R<Vec<_>>>()?, true)
            }
            Some(_) => (p.ty.iter().map(one).collect::<R<_>>()?, false),
            None => return Err(bad(p.span)),
        };
        let required = match &p.default {
            None => true,
            Some(ast::Expr { kind: AK::List(items), .. }) if many && items.is_empty() => false,
            Some(d) => return Err(form(d.span, "what an app may leave out is a list, empty then: `pages: [fn] = []`")),
        };
        if let Some(n) = p.notes.iter().find(|n| n.path.dotted() != "on") {
            return Err(form(n.span, "a shape parameter may carry `@on(<trigger of this library>)`"));
        }
        let mut triggers = clauses(&p.notes, "on");
        let trigger = triggers.next().map(|t| match t.as_name() {
            Some(name) if kinds == ["rule"] => Ok(name.to_string()),
            Some(_) => Err(form(t.span, "only a rule carries a trigger")),
            None => Err(form(t.span, "a shape parameter may carry `@on(<trigger of this library>)`")),
        });
        if let Some(second) = triggers.next() {
            return Err(form(second.span, "one trigger is enough"));
        }
        Ok(ShapeParam {
            name: p.name.name.clone(),
            kinds,
            words: Vec::new(),
            many,
            required,
            exposed: false,
            trigger: trigger.transpose()?,
        })
    }

    /// The kinds and the triggers a shape names are words that the library has: all of them are known now.
    pub(crate) fn check_shape(&mut self, tree: &Tree) -> R<()> {
        let shapes = || tree.file.decls.iter().filter(|d| d.kind.dotted() == "app");
        for (i, p) in shapes().flat_map(|d| d.params.iter().flatten()).enumerate() {
            let kinds = match p.ty.as_ref().map(|t| (t, &t.kind)) {
                Some((_, AK::List(items))) => items.iter().map(|a| &a.value).collect(),
                Some((one, _)) => vec![one],
                None => Vec::new(),
            };
            let mut words = Vec::new();
            for e in kinds {
                let Some(word) = e.as_name().filter(|k| !CORE_KINDS.contains(k)) else { continue };
                let Some(kind) = self.kinds_near(tree.module).find(|k| self.prog.kind(*k).info.name == word) else {
                    let what = format!("`{word}` is neither a core kind nor a kind of this library or of one it uses");
                    return Err(IrError::error("E-KIND-UNKNOWN", e.span, what));
                };
                self.record(e.span, NameTarget::Decl(DeclRef::Kind(kind)));
                words.push(kind);
            }
            let app = self.prog.modules[tree.module.index()].words.app.as_mut();
            if let Some(param) = app.and_then(|app| app.params.get_mut(i)) {
                param.words = words;
            }
        }
        let words = &self.prog.module(tree.module).words;
        for t in shapes().flat_map(|d| d.params.iter().flatten()).flat_map(|p| clauses(&p.notes, "on")) {
            let own = words.notes.iter().map(|n| self.prog.note(*n)).filter(|n| n.is_trigger());
            if !own.map(|n| &n.info.name).any(|n| Some(n.as_str()) == t.as_name()) {
                return Err(form(t.span, "a shape parameter may carry `@on(<trigger of this library>)`"));
            }
        }
        Ok(())
    }
}

/// Whether `decl` is a function that only a template calls: `given`, `path`, `raised`. No table has it, since no
/// program does.
fn of_a_template(decl: &ast::Decl) -> bool {
    matches!(&decl.tail, Tail::Body(ast::Body::Foreign { lang, .. }) if matches!(lang.name.as_str(), "expand" | "check"))
}

/// Its declaration says what the toolchain does.
fn template_fn(sources: &SourceMap, decl: &ast::Decl) -> R<()> {
    let Tail::Body(ast::Body::Foreign { lang, symbol }) = &decl.tail else { return Ok(()) };
    let span = Span::new(lang.span.file, lang.span.lo, symbol.span.hi);
    let takes = match Native::find(&lang.name, &symbol.raw) {
        Some(Native::Expand(ExpandOp::Given)) => "(Name) -> Bool",
        Some(Native::Expand(ExpandOp::Path)) => "(Name) -> Text",
        Some(Native::Check(CheckOp::Raised)) => "(Name) -> Set[Text]",
        _ => {
            let what = format!("the toolchain knows no function `foreign {} \"{}\"`", lang.name, symbol.raw);
            return Err(form(span, what));
        }
    };
    let text = |e: &ast::Expr| sources.slice(e.span).split_whitespace().collect::<String>();
    let params: Option<Vec<String>> = decl.params.iter().flatten().map(|p| p.ty.as_ref().map(text)).collect();
    let result = decl.result.as_ref().map(|r| text(&r.ty)).unwrap_or_default();
    let says = format!("({}) -> {result}", params.unwrap_or_default().join(", "));
    if says != takes || !decl.notes.iter().all(|n| n.path.dotted() == "why") {
        return Err(
            form(decl.name.span, format!("this function of the toolchain is `{takes}`")).with_expected(takes, says)
        );
    }
    Ok(())
}

/// What a file is to the module it is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Ordinary declarations: a file of the project, a library's `contract.slg`.
    Module,
    /// `vocab.slg`.
    Vocabulary,
    /// `pretend.slg`.
    Pretend,
}

impl Role {
    /// Whether `d` may stand in such a file.
    fn holds(self, d: &ast::Decl) -> R<()> {
        let kind = d.kind.dotted();
        let pretend = kind == "handler" && matches!(d.tail, Tail::Body(_));
        match (self, kind.as_str()) {
            (Role::Module, _) | (Role::Pretend, "handler") if self == Role::Module || pretend => Ok(()),
            (Role::Pretend, _) => {
                Err(form(d.kind.span, "pretend.slg declares pretends only: `handler Kept() = { .. }`"))
            }
            (_, "handler") if pretend => Err(form(d.span, "a library's pretend is in its pretend.slg")),
            (_, "note" | "handler" | "type" | "fn" | "app" | "kind") => Ok(()),
            (_, other) => {
                let what =
                    format!("a vocabulary declares words, types and functions; a `{other}` belongs in contract.slg");
                Err(form(d.kind.span, what))
            }
        }
    }
}
