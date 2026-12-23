//! The declaration tables of a resolved program.

mod app;
mod check;
mod code;
mod data;

pub use app::*;
pub use check::*;
pub use code::*;
pub use data::*;

use crate::expr::Lambda;
use crate::ids::*;
use crate::library::{Handler, HandlerOp, Library};
use crate::names::NameUse;
use spec_lang_syntax::{FileId, Location, SourceMap, Span, ast};
use std::sync::Arc;

/// A whole resolved program. Every table is indexed by its id type; every
/// declaration knows its module and span.
#[derive(Debug)]
pub struct Program {
    /// Every file read; spans index into it.
    pub sources: SourceMap,
    /// `modules[0]` is the built-in `core` module (no file).
    pub modules: Vec<Module>,
    pub types: Vec<TypeDecl>,
    pub consts: Vec<ConstDecl>,
    pub states: Vec<StateDecl>,
    pub fns: Vec<FnDecl>,
    pub rules: Vec<RuleDecl>,
    pub tests: Vec<TestDecl>,
    pub laws: Vec<LawDecl>,
    pub apps: Vec<AppDecl>,
    pub lambdas: Vec<Lambda>,
    /// The built-in `Option[T] = Some(value: T) | none`: tag 0 is `Some`, tag 1 `none`.
    pub option_type: TypeId,
    /// The built-in `Result[T] = Ok(value: T) | Err(error)`: tag 0 is `Ok`, tag 1 `Err`.
    /// A trace step's `reply` is one; `Err` holds the failure.
    pub result_type: TypeId,
    /// Every library a `use` loaded, in load order ([`crate::library`]).
    pub libraries: Vec<Library>,
    /// Every handler of a loaded library, shared by the libraries that offer it.
    pub handlers: Vec<Handler>,
    /// What each name in the text means, by file, then by offset; a word has one entry at most.
    pub names: Vec<NameUse>,
}

/// The tag of `Some` in [`Program::option_type`].
pub const SOME_TAG: u32 = 0;
/// The tag of `none` in [`Program::option_type`].
pub const NONE_TAG: u32 = 1;
/// The tag of `Ok` in [`Program::result_type`].
pub const OK_TAG: u32 = 0;
/// The tag of `Err` in [`Program::result_type`].
pub const ERR_TAG: u32 = 1;

impl Program {
    pub fn module(&self, id: ModuleId) -> &Module {
        &self.modules[id.index()]
    }
    pub fn ty(&self, id: TypeId) -> &TypeDecl {
        &self.types[id.index()]
    }
    pub fn constant(&self, id: ConstId) -> &ConstDecl {
        &self.consts[id.index()]
    }
    pub fn state(&self, id: StateId) -> &StateDecl {
        &self.states[id.index()]
    }
    pub fn func(&self, id: FnId) -> &FnDecl {
        &self.fns[id.index()]
    }
    pub fn rule(&self, id: RuleId) -> &RuleDecl {
        &self.rules[id.index()]
    }
    pub fn test(&self, id: TestId) -> &TestDecl {
        &self.tests[id.index()]
    }
    pub fn law(&self, id: LawId) -> &LawDecl {
        &self.laws[id.index()]
    }
    pub fn app(&self, id: AppId) -> &AppDecl {
        &self.apps[id.index()]
    }
    pub fn lambda(&self, id: LambdaId) -> &Lambda {
        &self.lambdas[id.index()]
    }

    /// What every declaration has, for any declaration.
    pub fn info(&self, d: DeclRef) -> &DeclInfo {
        match d {
            DeclRef::Type(i) => &self.ty(i).info,
            DeclRef::Const(i) => &self.constant(i).info,
            DeclRef::State(i) => &self.state(i).info,
            DeclRef::Fn(i) => &self.func(i).info,
            DeclRef::Rule(i) => &self.rule(i).info,
            DeclRef::Test(i) => &self.test(i).info,
            DeclRef::Law(i) => &self.law(i).info,
            DeclRef::App(i) => &self.app(i).info,
        }
    }

    /// A declaration by qualified name (`todo.board.done`) or by a dotted
    /// suffix of it (`board.done`, `done`) when exactly one matches.
    pub fn find_decl(&self, name: &str) -> Result<DeclRef, Vec<String>> {
        let suffix = format!(".{name}");
        let hits: Vec<DeclRef> = self
            .modules
            .iter()
            .skip(1)
            .flat_map(|m| m.decls.iter().copied())
            .filter(|d| {
                let q = self.qualified(self.info(*d));
                q == name || q.ends_with(&suffix)
            })
            .collect();
        match hits.as_slice() {
            [one] => Ok(*one),
            many => Err(many.iter().map(|d| self.qualified(self.info(*d))).collect()),
        }
    }

    /// The tree a declaration was read from; `None` for one of the core library.
    pub fn ast_of(&self, d: DeclRef) -> Option<&ast::Decl> {
        let info = self.info(d);
        let decls = &self.module(info.module).ast.as_ref()?.decls;
        decls.get(decls.binary_search_by_key(&info.span.lo, |decl| decl.span.lo).ok()?)
    }

    /// The name that covers a byte of a file.
    pub fn name_at(&self, file: FileId, offset: u32) -> Option<&NameUse> {
        let after = self.names.partition_point(|n| (n.span.file, n.span.lo) <= (file, offset));
        let name = self.names.get(after.checked_sub(1)?)?;
        (name.span.file == file && offset < name.span.hi).then_some(name)
    }

    /// `path:line:col` of a span.
    pub fn location(&self, span: Span) -> Location {
        self.sources.location(span)
    }

    /// The source text a span covers.
    pub fn snippet(&self, span: Span) -> &str {
        self.sources.slice(span)
    }

    /// A module by its dotted name.
    pub fn find_module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }

    pub fn handler(&self, id: HandlerId) -> &Handler {
        &self.handlers[id.index()]
    }

    /// The operation an effect call or read names.
    pub fn effect_op(&self, e: crate::expr::Effect) -> Option<&HandlerOp> {
        self.handlers.get(e.handler.index())?.ops.get(e.op as usize)
    }

    /// `out.line`: an effect as written in source.
    pub fn effect_name(&self, e: crate::expr::Effect) -> String {
        let h = self.handler(e.handler);
        format!("{}.{}", h.name, self.effect_op(e).map(|o| o.name.as_str()).unwrap_or("?"))
    }

    /// A loaded library by name.
    pub fn library(&self, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|l| l.name == name)
    }

    /// Every effect label a loaded library's handler adds (`screen.write`):
    /// what a `foreign` declaration may state.
    pub fn world_labels(&self) -> std::collections::BTreeSet<String> {
        self.handlers.iter().flat_map(|h| h.labels.iter().cloned()).collect()
    }

    /// `module.name` of a declaration, for reports.
    pub fn qualified(&self, info: &DeclInfo) -> String {
        format!("{}.{}", self.module(info.module).name, info.name)
    }
}

/// One `.slg` file. Declaration order carries no meaning but is kept for
/// reports and printers.
#[derive(Debug)]
pub struct Module {
    pub id: ModuleId,
    /// Dotted: `todo.model`.
    pub name: String,
    /// The file as given to the loader; empty for `core`.
    pub path: String,
    pub uses: Vec<UseItem>,
    /// Libraries named by `use` ([`crate::library`]).
    pub vocabularies: Vec<String>,
    pub decls: Vec<DeclRef>,
    /// The library whose `contract.slg` this module is; `None` for the project's own.
    pub library: Option<String>,
    /// The file as parsed; `None` for `core`.
    pub ast: Option<Arc<ast::File>>,
}

/// What one `use` bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseItem {
    /// `use a.b;` binds `b` to module `a.b`.
    Module { alias: String, module: ModuleId, span: Span },
    /// `use a.b.c;` binds `c` to a declaration of `a.b` (and, for a sum type, its variants).
    Decl { name: String, decl: DeclRef, span: Span },
    /// `use cli;`: a library.
    Vocabulary { name: String, span: Span },
}

/// What every declaration has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclInfo {
    pub module: ModuleId,
    pub name: String,
    /// The whole declaration, notes included.
    pub span: Span,
    /// Its name.
    pub name_span: Span,
    pub is_pub: bool,
    /// `@why("...")`.
    pub why: Option<String>,
    /// Where that note stands.
    pub why_span: Option<Span>,
}
