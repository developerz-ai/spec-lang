//! The declaration tables of a resolved program.

mod app;
pub(crate) mod causes;
mod check;
mod code;
mod data;
mod device;
mod event;
mod flow;
mod handler;
mod kind;
mod label;
mod layout;
mod note;
mod rows;

pub use app::*;
pub use check::*;
pub use code::*;
pub use data::*;
pub use device::*;
pub use event::*;
pub use flow::*;
pub use handler::*;
pub use kind::*;
pub use label::*;
pub use layout::*;
pub use note::*;
pub use rows::*;

use crate::core::Core;
use crate::expr::Lambda;
use crate::ids::*;
use crate::library::Library;
use crate::lower::FREE_NAMES;
use crate::names::NameUse;
use crate::patterns::Regex;
use crate::ty::{Claim, Ty};
use spec_lang_syntax::{FileId, Location, SourceMap, Span, ast};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A whole resolved program. Every table is indexed by its id type; every
/// declaration knows its module and span.
#[derive(Debug)]
pub struct Program {
    /// Every file read; spans index into it.
    pub sources: SourceMap,
    /// `modules[0]` is the core library: no path, though it has a tree. Then the project's, then those of libraries; the ones that
    /// have only words ([`Module::is_words_only`]) are the last.
    pub modules: Vec<Module>,
    pub types: Vec<TypeDecl>,
    pub consts: Vec<ConstDecl>,
    pub states: Vec<StateDecl>,
    pub fns: Vec<FnDecl>,
    /// Rules and tasks.
    pub rules: Vec<RuleDecl>,
    pub tests: Vec<TestDecl>,
    pub laws: Vec<LawDecl>,
    pub apps: Vec<AppDecl>,
    pub events: Vec<EventDecl>,
    pub flows: Vec<FlowDecl>,
    /// The program's own, then those of its libraries. Two libraries may offer one.
    pub handlers: Vec<Handler>,
    pub pretends: Vec<Pretend>,
    pub notes: Vec<NoteSig>,
    pub kinds: Vec<KindSig>,
    pub devices: Vec<DeviceDecl>,
    /// The layouts that are no device.
    pub layouts: Vec<LayoutDecl>,
    /// Every `where` claim, in the order it was read.
    pub claims: Vec<Claim>,
    pub lambdas: Vec<Lambda>,
    /// Each different text of a `re".."`, ascending.
    pub patterns: Vec<Arc<Regex>>,
    /// Every use of a word that stands for declarations.
    pub expansions: Vec<Expansion>,
    /// The functions, rules, laws and tests written inside a type: `(Bitmap, "clear")`.
    pub members: BTreeMap<(TypeId, String), DeclRef>,
    /// The built-in `Option[T] = Some(value: T) | none`: tag 0 is `Some`, tag 1 `none`.
    pub option_type: TypeId,
    /// The built-in `Result[T] = Ok(value: T) | Err(error)`: tag 0 is `Ok`, tag 1 `Err`.
    /// A trace step's `reply` is one; `Err` holds the failure.
    pub result_type: TypeId,
    /// Stands where a written type means nothing, which is told: nothing more is said of it. No program that loads has it.
    pub unknown_type: Option<TypeId>,
    /// What every program has without a `use`.
    pub core: Core,
    /// Every library a `use` loaded, in load order ([`crate::library`]).
    pub libraries: Vec<Library>,
    /// What each name in the text means, by file, then by offset; a word has one entry at most.
    pub names: Vec<NameUse>,
    /// Where a word is a type of the language though something of the program has its name: `Time` beside a variant
    /// `Time`. It has no entry in `names`, and who looks for its name in a module finds what it does not mean.
    pub of_language: BTreeSet<(FileId, u32)>,
    /// Expressions are numbered `0..expr_count` ([`crate::Expr::id`]).
    pub expr_count: u32,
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
    pub fn event(&self, id: EventId) -> &EventDecl {
        &self.events[id.index()]
    }
    pub fn flow(&self, id: FlowId) -> &FlowDecl {
        &self.flows[id.index()]
    }
    pub fn handler(&self, id: HandlerId) -> &Handler {
        &self.handlers[id.index()]
    }
    pub fn pretend(&self, id: PretendId) -> &Pretend {
        &self.pretends[id.index()]
    }
    pub fn note(&self, id: NoteId) -> &NoteSig {
        &self.notes[id.index()]
    }
    pub fn kind(&self, id: KindId) -> &KindSig {
        &self.kinds[id.index()]
    }
    /// The device whose registers are the fields of `ty`.
    pub fn device_of(&self, ty: TypeId) -> Option<DeviceId> {
        let at = self.devices.iter().position(|d| d.ty == ty)?;
        u32::try_from(at).ok().map(DeviceId)
    }

    pub fn device(&self, id: DeviceId) -> &DeviceDecl {
        &self.devices[id.index()]
    }
    pub fn claim(&self, id: ClaimId) -> &Claim {
        &self.claims[id.index()]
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
            DeclRef::Event(i) => &self.event(i).info,
            DeclRef::Flow(i) => &self.flow(i).info,
            DeclRef::Handler(i) => &self.handler(i).info,
            DeclRef::Pretend(i) => &self.pretend(i).info,
            DeclRef::Note(i) => &self.note(i).info,
            DeclRef::Kind(i) => &self.kind(i).info,
            DeclRef::Device(i) => &self.device(i).info,
        }
    }

    pub(crate) fn info_mut(&mut self, d: DeclRef) -> &mut DeclInfo {
        match d {
            DeclRef::Type(i) => &mut self.types[i.index()].info,
            DeclRef::Const(i) => &mut self.consts[i.index()].info,
            DeclRef::State(i) => &mut self.states[i.index()].info,
            DeclRef::Fn(i) => &mut self.fns[i.index()].info,
            DeclRef::Rule(i) => &mut self.rules[i.index()].info,
            DeclRef::Test(i) => &mut self.tests[i.index()].info,
            DeclRef::Law(i) => &mut self.laws[i.index()].info,
            DeclRef::App(i) => &mut self.apps[i.index()].info,
            DeclRef::Event(i) => &mut self.events[i.index()].info,
            DeclRef::Flow(i) => &mut self.flows[i.index()].info,
            DeclRef::Handler(i) => &mut self.handlers[i.index()].info,
            DeclRef::Pretend(i) => &mut self.pretends[i.index()].info,
            DeclRef::Note(i) => &mut self.notes[i.index()].info,
            DeclRef::Kind(i) => &mut self.kinds[i.index()].info,
            DeclRef::Device(i) => &mut self.devices[i.index()].info,
        }
    }

    /// `@on(...)` of `d`, in written order.
    pub fn triggers(&self, d: DeclRef) -> &[Trigger] {
        match d {
            DeclRef::Rule(r) => &self.rule(r).triggers,
            DeclRef::Fn(f) => &self.func(f).triggers,
            _ => &[],
        }
    }

    /// Every note of a library or a program on `d`, in written order: what calls it (`@on`), then the others.
    pub fn note_uses(&self, d: DeclRef) -> Vec<&NoteUse> {
        let app = if let DeclRef::App(a) = d { self.app(a).notes.as_slice() } else { &[] };
        self.triggers(d).iter().filter_map(Trigger::word).chain(app).chain(&self.info(d).words).collect()
    }

    /// The kind a source declares it with: `rule`, `task`, `layout`.
    pub fn kind_of(&self, d: DeclRef) -> &'static str {
        match d {
            DeclRef::Rule(r) => self.rule(r).kind.as_str(),
            d => d.kind(),
        }
    }

    /// The declarations of the program and of the libraries it uses, but none of core: what is checked, listed, drawn
    /// and printed.
    pub fn own(&self) -> impl Iterator<Item = DeclRef> {
        self.modules.iter().skip(1).flat_map(|m| m.decls.iter().copied())
    }

    /// The types of which a rule takes or gives an owned value.
    pub fn owned_types(&self) -> BTreeSet<TypeId> {
        let of = |r: &RuleDecl| {
            let given = r.params.iter().filter(|x| x.mode == Mode::Own).map(|x| &x.ty);
            let types = given.chain(r.result.as_ref().filter(|_| r.result_own));
            types.filter_map(|t| if let Ty::Named(t, _) = t { Some(*t) } else { None }).collect::<Vec<_>>()
        };
        self.rules.iter().flat_map(of).collect()
    }

    /// What the program takes as true without showing it, `@assume("reason")`, each with the declaration that does.
    pub fn assumed(&self) -> impl Iterator<Item = (String, &str)> {
        let infos = self.own().map(|d| self.info(d));
        infos.filter_map(|info| Some((self.qualified(info), info.assume.as_ref()?.reason.as_str())))
    }

    /// What is written of a call's cost and nothing here can judge, each with its declaration: `@within(20us)` of a `fn` or
    /// a rule, that of a task without `over:`, and `@alloc(none)` of a body that is not here. In a test no time passes
    /// within a call, and in a trace any does.
    pub fn stated(&self) -> impl Iterator<Item = (String, &str)> {
        let budgets = self.own().filter_map(|d| match d {
            DeclRef::Fn(f) => Some((&self.func(f).info, &self.func(f).budget, &self.func(f).body)),
            DeclRef::Rule(r) => Some((&self.rule(r).info, &self.rule(r).budget, &self.rule(r).body)),
            _ => None,
        });
        budgets.flat_map(|(info, budget, body)| {
            let within = budget.within.as_ref().filter(|w| w.over == Over::Report).map(|w| w.span);
            let no_alloc = budget.no_alloc.filter(|_| body.expr().is_none());
            let notes = within.into_iter().chain(no_alloc);
            notes.map(|note| (self.qualified(info), self.snippet(note)))
        })
    }

    /// The state of a module that has one: a world seen from there stands for it (`s.before[k]`).
    pub fn only_state(&self, m: ModuleId) -> Option<StateId> {
        let mut own =
            self.module(m).decls.iter().filter_map(|d| if let DeclRef::State(s) = d { Some(*s) } else { None });
        own.next().filter(|_| own.next().is_none())
    }

    /// Whether core declares it.
    pub fn is_core(&self, info: &DeclInfo) -> bool {
        info.module == ModuleId(0)
    }

    /// Whether core has something that is called by this name alone: `now()`, `race(..)`.
    pub fn has_free(&self, name: &str) -> bool {
        let is_called = |d: &DeclRef| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_));
        let mut core =
            self.modules.iter().take(1).flat_map(|m| &m.decls).filter(|d| is_called(d)).map(|d| self.info(*d));
        FREE_NAMES.contains(&name) || core.any(|info| info.is_pub && info.name == name)
    }

    /// A declaration by qualified name (`todo.board.done`) or by a dotted
    /// suffix of it (`board.done`, `done`) when exactly one matches.
    pub fn find_decl(&self, name: &str) -> Result<DeclRef, Vec<String>> {
        let suffix = format!(".{name}");
        // A part of a use of a kind is `Taken.status`, never `status`.
        let whole = |own: &str| name.strip_suffix(own).is_some_and(|before| before.is_empty() || before.ends_with('.'));
        let hits: Vec<DeclRef> = self
            .own()
            .filter(|d| {
                let info = self.info(*d);
                let q = self.qualified(info);
                q == name || whole(&info.name) && q.ends_with(&suffix)
            })
            .collect();
        match hits.as_slice() {
            [one] => Ok(*one),
            // A type and a state of one use: its name is the type's.
            [one, rest @ ..] if rest.iter().all(|d| self.one_use(*one, *d)) => {
                Ok(self.expansion(*one).and_then(Expansion::decl).unwrap_or(*one))
            }
            many => Err(many.iter().map(|d| self.qualified(self.info(*d))).collect()),
        }
    }

    /// The tree a declaration was read from: for what a use of a kind declares, the use. `None` for one of the core
    /// library, and for a part of a use.
    pub fn ast_of(&self, d: DeclRef) -> Option<&ast::Decl> {
        if self.is_part(d) {
            return None;
        }
        let info = self.info(d);
        let mut decls = &self.module(info.module).ast.as_ref()?.decls;
        loop {
            let last = decls.partition_point(|decl| decl.span.lo <= info.span.lo).checked_sub(1)?;
            let decl = &decls[last];
            if decl.span.lo == info.span.lo {
                return Some(decl);
            }
            // A member stands in the braces of its type.
            let ast::Tail::Children(inside) = &decl.tail else { return None };
            decls = inside;
        }
    }

    /// The name that covers a byte of a file.
    pub fn name_at(&self, file: FileId, offset: u32) -> Option<&NameUse> {
        let after = self.names.partition_point(|n| (n.span.file, n.span.lo) <= (file, offset));
        let name = self.names.get(after.checked_sub(1)?)?;
        (name.span.file == file && offset < name.span.hi).then_some(name)
    }

    /// The declaration `name` in the braces of a type.
    pub fn member(&self, of: TypeId, name: &str) -> Option<DeclRef> {
        let mut named = self.members.range((of, name.to_string())..);
        named.next().filter(|((t, n), _)| *t == of && n == name).map(|(_, d)| *d)
    }

    /// Whether what stands at `at` is in the text of `d` itself, and in that of none of its members.
    pub fn is_of(&self, d: DeclRef, at: Span) -> bool {
        let holds = |of: Span| of.file == at.file && of.lo <= at.lo && at.hi <= of.hi;
        let DeclRef::Type(t) = d else { return holds(self.info(d).span) };
        let mut members = self.members.range((t, String::new())..).take_while(|((of, _), _)| *of == t);
        holds(self.info(d).span) && !members.any(|(_, m)| !self.is_part(*m) && holds(self.info(*m).span))
    }

    /// Every declaration `name` in the braces of some type: what `x.name(..)` may be while nobody knows the type of `x`.
    pub fn members_named(&self, name: &str) -> impl Iterator<Item = DeclRef> {
        self.members.iter().filter(move |((_, n), _)| n == name).map(|(_, d)| *d)
    }

    /// The names that stand in `span`, in the order written.
    pub fn names_in(&self, span: Span) -> impl Iterator<Item = &NameUse> {
        let from = self.names.partition_point(|n| (n.span.file, n.span.lo) < (span.file, span.lo));
        self.names[from..].iter().take_while(move |n| n.span.file == span.file && n.span.hi <= span.hi)
    }

    /// `path:line:col` of a span.
    pub fn location(&self, span: Span) -> Location {
        self.sources.location(span)
    }

    /// Whether this is a file of a library: whoever writes the program cannot change it.
    pub fn is_of_a_library(&self, file: FileId) -> bool {
        let path = self.sources.get(file).map(|f| f.path.as_str());
        self.modules.iter().any(|m| m.library.is_some() && Some(m.path.as_str()) == path)
    }

    /// The source text a span covers.
    pub fn snippet(&self, span: Span) -> &str {
        self.sources.slice(span)
    }

    /// A module with declarations, by its dotted name.
    pub fn find_module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name && !m.is_words_only())
    }

    /// The operation an effect call or read names.
    pub fn effect_op(&self, e: crate::expr::Effect) -> Option<&HandlerOp> {
        self.handlers.get(e.handler.index())?.ops.get(e.op as usize)
    }

    /// `out.line`: an effect as written in source.
    pub fn effect_name(&self, e: crate::expr::Effect) -> String {
        let h = self.handler(e.handler);
        format!("{}.{}", h.info.name, self.effect_op(e).map(|o| o.name.as_str()).unwrap_or("?"))
    }

    /// A loaded library by name.
    pub fn library(&self, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|l| l.name == name)
    }

    /// The words a library gives a module that uses it.
    pub fn words(&self, library: &Library) -> &Words {
        &self.module(library.module).words
    }

    /// The note or trigger `name` of a library.
    pub fn library_note(&self, library: &Library, name: &str) -> Option<NoteId> {
        self.words(library).offered_notes().find(|n| self.note(*n).info.name == name)
    }

    /// The handlers a module that uses a library may call: its own, then those it offers from others.
    pub fn library_handlers(&self, library: &Library) -> impl Iterator<Item = HandlerId> {
        self.words(library).offered()
    }

    /// Whether `d` belongs to the words a library adds to the language, which no module has among its declarations.
    pub fn is_word(&self, d: DeclRef) -> bool {
        let module = self.module(self.info(d).module);
        let word = matches!(d, DeclRef::Handler(_) | DeclRef::Pretend(_) | DeclRef::Note(_) | DeclRef::Kind(_));
        module.library.is_some() && (word || module.words.decls.contains(&d))
    }

    /// Whether the word `d` goes by its bare name in a module because of its `use` item `u`.
    pub fn comes_through(&self, d: DeclRef, u: &UseItem) -> bool {
        let from = match u {
            UseItem::Module { module, .. } => *module,
            UseItem::Vocabulary { name, .. } => match self.library(name) {
                Some(library) => library.module,
                None => return false,
            },
            UseItem::Decl { .. } => return false,
        };
        let words = &self.module(from).words;
        match d {
            DeclRef::Handler(h) => words.offered().any(|x| x == h),
            DeclRef::Note(n) => words.offered_notes().any(|x| x == n),
            DeclRef::Kind(k) => words.offered_kinds().any(|x| x == k),
            DeclRef::Pretend(_) => self.info(d).module == from,
            _ => words.decls.contains(&d),
        }
    }

    /// Who declares a word: a library by its name, a program's own module by its.
    pub fn declared_by(&self, word: &DeclInfo) -> &str {
        let m = self.module(word.module);
        m.library.as_deref().unwrap_or(&m.name)
    }

    /// The pretends of a handler that could answer unasked: declared in its module, and with nothing to be told.
    pub fn ready_pretends(&self, h: HandlerId) -> Vec<PretendId> {
        let home = self.handler(h).info.module;
        let all = (0..).map(PretendId).zip(&self.pretends).filter(|(_, p)| p.handler == h && p.info.module == home);
        all.filter(|(_, p)| p.is_ready()).map(|(id, _)| id).collect()
    }

    /// The pretend the engine runs for a handler when no test names one: the only one that could.
    pub fn pretend_of(&self, h: HandlerId) -> Option<&Pretend> {
        self.handler(h).pretend.map(|p| self.pretend(p))
    }

    /// Every effect label a loaded library's handler adds (`screen.write`):
    /// what a `foreign` declaration may state.
    pub fn world_labels(&self) -> std::collections::BTreeSet<String> {
        let own = self.handlers.iter().filter(|h| !self.is_core(&h.info));
        own.flat_map(|h| h.labels.iter().cloned()).collect()
    }

    /// `module.name` of a declaration, for reports.
    pub fn qualified(&self, info: &DeclInfo) -> String {
        format!("{}.{}", self.module(info.module).name, info.name)
    }

    /// What a declaration is called in the text of the module `from`: its name at home, elsewhere what a `use` binds it
    /// to. `None` where no `use` of that module reaches it, or nothing may: a name that is not `pub`, but for a test and
    /// for a state, which tests and laws read. What a library or the core declares keeps its name.
    pub fn name_in(&self, from: ModuleId, d: DeclRef) -> Option<String> {
        let info = self.info(d);
        let home = self.module(info.module);
        if info.module == from || home.library.is_some() || home.ast.is_none() {
            return Some(info.name.clone());
        }
        let seen = info.is_pub || matches!(d, DeclRef::State(_) | DeclRef::Test(_));
        self.module(from).uses.iter().filter(|_| seen).find_map(|u| match u {
            UseItem::Decl { decl, name, .. } if *decl == d => Some(name.clone()),
            UseItem::Module { module, alias, .. } if *module == info.module => Some(format!("{alias}.{}", info.name)),
            _ => None,
        })
    }

    /// Whether module `m` declares something of this name.
    pub fn declares(&self, m: ModuleId, name: &str) -> bool {
        self.module(m).decls.iter().any(|d| self.info(*d).name == name)
    }

    /// Those of `name`, `name_2`, `name_3` that nothing in module `m` is called yet: what is written for somebody to paste
    /// there is taken a second time too.
    pub fn free_names<'p>(&'p self, m: ModuleId, name: &'p str) -> impl Iterator<Item = String> + 'p {
        let names = std::iter::once(name.to_string()).chain((2..).map(move |n| format!("{name}_{n}")));
        names.filter(move |name| !self.declares(m, name))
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
    /// The library this module is; `None` for the project's own.
    pub library: Option<String>,
    /// The kinds, notes, handlers and app shape it declares. Those of a library are not among its `decls`.
    pub words: Words,
    /// The file as parsed: a library's is its `contract.slg`, core's its `vocab.slg`. `None` for a library without one.
    pub ast: Option<Arc<ast::File>>,
}

impl Module {
    /// One with nothing in it yet.
    pub(crate) fn new(id: ModuleId, name: String, path: String, ast: Option<Arc<ast::File>>) -> Self {
        Module {
            id,
            name,
            path,
            uses: Vec::new(),
            vocabularies: Vec::new(),
            decls: Vec::new(),
            library: None,
            words: Words::default(),
            ast,
        }
    }

    /// A library that has words and no ordinary declaration: nothing prints or draws it.
    pub fn is_words_only(&self) -> bool {
        self.library.is_some() && self.ast.is_none()
    }
}

/// What a module adds to the language of those who use it.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub kinds: Vec<KindId>,
    pub notes: Vec<NoteId>,
    pub handlers: Vec<HandlerId>,
    /// Handlers, notes and kinds of other libraries it offers: `use cli.out;`.
    pub offers: Vec<DeclRef>,
    pub pretends: Vec<PretendId>,
    pub app: Option<AppShape>,
    /// The types and functions of a `vocab.slg`: what its words are made of, and with `pub` a name for whoever uses the
    /// library. In the tables they stand behind the declarations of the program.
    pub decls: Vec<DeclRef>,
    /// The functions that only a template calls, `given`: a use is opened before anything is declared, so no table has
    /// them.
    pub of_templates: Vec<String>,
    /// The modules whose `of_templates` the kinds of this one call.
    pub asks: BTreeSet<ModuleId>,
}

impl Words {
    /// The handlers it gives: its own, then those of others.
    pub fn offered(&self) -> impl Iterator<Item = HandlerId> {
        let others = self.offers.iter().filter_map(|d| if let DeclRef::Handler(h) = d { Some(h) } else { None });
        self.handlers.iter().chain(others).copied()
    }

    /// The notes it gives, likewise.
    pub fn offered_notes(&self) -> impl Iterator<Item = NoteId> {
        let others = self.offers.iter().filter_map(|d| if let DeclRef::Note(n) = d { Some(n) } else { None });
        self.notes.iter().chain(others).copied()
    }

    /// The kinds it gives, likewise.
    pub fn offered_kinds(&self) -> impl Iterator<Item = KindId> {
        let others = self.offers.iter().filter_map(|d| if let DeclRef::Kind(k) = d { Some(k) } else { None });
        self.kinds.iter().chain(others).copied()
    }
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
#[derive(Clone, Debug)]
pub struct DeclInfo {
    pub module: ModuleId,
    /// Dotted inside its module where it has an owner or a role: `Bitmap.clear`, `Taken.status`.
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
    /// Where `@uses(...)` stands. One that lists nothing still says something: that there is nothing.
    pub uses_span: Option<Span>,
    /// `@assume("reason")`.
    pub assume: Option<Assume>,
    /// `@pii @secret` on the declaration.
    pub labels: Vec<Label>,
    /// `@place(client)`.
    pub place: Option<Placed>,
    /// The type it is written inside.
    pub owner: Option<TypeId>,
    /// The use of a kind or a note it came from.
    pub origin: Option<Origin>,
    /// The library notes on it that are data or native, in written order.
    pub words: Vec<NoteUse>,
}

impl DeclInfo {
    /// Whether the text at `at` is of this declaration, and not of the template of the kind it is a use of.
    pub fn wrote(&self, at: Span) -> bool {
        at.file == self.span.file
    }

    /// A declaration named `name`, without notes.
    pub(crate) fn new(module: ModuleId, name: impl Into<String>, span: Span, name_span: Span) -> Self {
        DeclInfo {
            module,
            name: name.into(),
            span,
            name_span,
            is_pub: false,
            why: None,
            why_span: None,
            uses_span: None,
            assume: None,
            labels: Vec::new(),
            place: None,
            owner: None,
            origin: None,
            words: Vec::new(),
        }
    }
}

/// Where in an [`Expansion`] a declaration is.
#[derive(Clone, Debug)]
pub struct Origin {
    pub expansion: ExpansionId,
    /// `status`; empty for the declaration named as the use, `this`.
    pub role: String,
    /// The word whose template has it: `error`, or `@retain` for a note. Empty for what the source declares itself.
    pub word: String,
}

/// `@assume("reason")`: what the declaration claims is taken as true.
#[derive(Clone, Debug)]
pub struct Assume {
    pub reason: String,
    pub span: Span,
}

/// `@place(client)`: where the declaration runs or is kept.
#[derive(Clone, Debug)]
pub struct Placed {
    pub name: String,
    pub span: Span,
}
