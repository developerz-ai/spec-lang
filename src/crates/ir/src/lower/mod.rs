//! AST to IR. The passes, each over every module:
//!
//! 1. parse every file, then every library they `use` (`library`): a contract joins the modules, the files of words
//!    ([`Tree`]) go behind them;
//! 2. open every use of a kind into the declarations it stands for ([`crate::expand`]), then declare: one table entry
//!    per declaration, names into module scopes;
//! 3. resolve `use` items, and refuse import cycles;
//! 4. classify `type` bodies (alias, record, sum, rule set) and declare variants;
//! 5. give every rule set its rules (`rule_set`);
//! 6. lower signatures: the types first, layouts behind the others, for how a field stands as bytes is read off its type;
//!    then what words take, which is read off the types too, then everything else, and last what a note means, which can be
//!    a function;
//! 7. lower bodies and notes: what is wrong in one stands in it, and the rest of it is looked at (`told`);
//! 8. check what needs every body: an app field that names a rule has the
//!    trigger its library's shape asks for, and no declaration needs itself; find the moves of a flow that a rule is
//!    known to try before it runs; and give a state that says no start the one that its type has.
//!
//! The declarations of a module come first in each pass, then those of the files of words, then `libs/core`
//! ([`core`]), so that no id of a program depends on what it uses.
//!
//! No pass reads of a declaration what the same pass fills: the order of declarations means nothing.
//!
//! Errors are collected per declaration so one bad declaration does not hide the others; a pass that depends on a failed
//! one is skipped. Where only bodies are wrong the program goes on beside the errors ([`LoadFailure::rest`]).

mod constant;
pub(crate) mod core;
pub(crate) mod cx;
mod cycle;
mod decl;
mod expr;
pub(crate) mod library;
mod names;
pub(crate) mod note;
mod pattern;
mod raise;
mod reserved;
mod rule_set;
mod scope;
mod stmt;
mod template;
pub(crate) mod text;
mod theirs;
mod told;
mod ty;
mod uses;
mod walk;
mod writers;

use self::core::{CORE, CoreSource};
pub use self::decl::variant_written;
pub(crate) use self::expr::FREE_NAMES;
pub use self::expr::call::slots_of;
pub(crate) use self::library::Role;
pub use self::names::nearest;
pub use self::note::core_notes;
use self::raise::Raise;
use crate::core::{Core, CoreIds, CoreTable};
use crate::entries;
use crate::error::IrError;
use crate::expand::{self, Opened, Piece};
use crate::ids::*;
use crate::library::LibPath;
use crate::load::{LoadFailure, Rest, what_is_read};
use crate::names::{NameTarget, NameUse};
use crate::native::Native;
use crate::program::*;
use crate::ty::Generic;
use scope::Scopes;
use spec_lang_syntax::{FileId, SourceFile, SourceMap, Span, ast, is_name, parse_all};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use told::Told;

/// One file, parsed, and the module it is of. A library is one module made of several.
#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) module: ModuleId,
    pub(crate) file: Arc<ast::File>,
    pub(crate) is: Role,
    /// Its declarations that stand for more than themselves, by their places.
    pub(crate) opened: BTreeMap<usize, Opened>,
}

impl Tree {
    pub(crate) fn new(module: ModuleId, file: Arc<ast::File>, is: Role) -> Self {
        Tree { module, file, is, opened: BTreeMap::new() }
    }

    /// What it declares. In the place of one that stands for more, that, each with where in it it is.
    fn decls(&self) -> impl Iterator<Item = (&ast::Decl, Option<Origin>)> {
        self.file.decls.iter().enumerate().flat_map(|(i, decl)| {
            let opened = self.opened.get(&i);
            let parts = opened.into_iter().flat_map(|o| {
                let origin = |p: &Piece| Origin { expansion: o.expansion, role: p.role.clone(), word: p.word.clone() };
                o.pieces.iter().map(move |p| (&p.decl, Some(origin(p))))
            });
            opened.is_none().then_some((decl, None)).into_iter().chain(parts)
        })
    }
}

/// A declaration in the tables, and the tree it is read from.
#[derive(Clone, Copy)]
pub(crate) struct Entry<'t> {
    pub(crate) d: DeclRef,
    pub(crate) decl: &'t ast::Decl,
    /// It is what a use of a kind stands for: the file of the use. Its other files are those of the kind.
    pub(crate) of_use: Option<FileId>,
}

/// The error of a file whose path `use` cannot say: no other module could, and Rust and C++ have no name for it either.
fn no_module(path: &str, part: &str) -> IrError {
    let word = |c: char| if is_name(&format!("_{c}")) { c } else { '_' };
    let name: String = part.chars().map(word).collect();
    let name = if is_name(&name) { name } else { format!("_{name}") };
    IrError::load(format!("{path}: the path of a file is the name of its module, and `{part}` is no name"))
        .with_note(format!("call it `{name}`"))
}

pub(crate) fn lower_program(sources: Vec<(String, String, String)>, libs: &LibPath) -> Result<Program, LoadFailure> {
    let mut map = SourceMap::new();
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for (name, path, text) in sources {
        let id = map.add(SourceFile::new(path.clone(), text.clone(), 1));
        let (tree, wrong) = parse_all(id, &text);
        errors.extend(wrong.iter().map(IrError::syntax));
        files.push((name, path, tree));
    }
    if !errors.is_empty() {
        return Err(LoadFailure::of(map, errors));
    }
    let found = library::find_libraries(&mut files, &mut map, libs);
    let found = match found {
        Ok(f) => f,
        Err(errors) => return Err(LoadFailure::of(map, errors)),
    };
    let core = match CoreSource::read(&mut map) {
        Ok(core) => core,
        Err(errors) => return Err(LoadFailure::of(map, errors)),
    };
    let mut lw = Lowerer::new(map, libs.clone());
    lw.run(files, found, &core);
    let mut errors = std::mem::take(&mut lw.errors);
    errors.iter_mut().for_each(|e| lw.prog.blame(e));
    // What a kind writes into more than one declaration is wrong at one place.
    let (mut told, all) = (BTreeSet::new(), errors.clone());
    errors.retain(|e| told.insert((e.code, e.span.map(|at| (at.file, at.lo, at.hi)), e.message.clone())));
    lw.errors = errors;
    lw.prog.names = lw.names.into_inner().into_values().collect();
    lw.prog.of_language = lw.of_language.into_inner();
    crate::number::number(&mut lw.prog);
    if lw.errors.is_empty() {
        let asks: Vec<_> = (0..lw.prog.rules.len()).map(|i| entries::asks(&lw.prog, RuleId(next_id(i)))).collect();
        lw.prog.rules.iter_mut().zip(asks).for_each(|(r, asks)| r.asks = asks);
    }
    if lw.errors.is_empty() {
        return Ok(lw.prog);
    }
    let failure = LoadFailure::of(lw.prog.sources.clone(), lw.errors);
    let rest = lw.is_whole.then_some(Rest { prog: lw.prog, unread: lw.unread, told: all });
    Err(LoadFailure { rest: rest.map(Box::new), ..failure })
}

/// The program being built, the module scopes, and the errors so far.
pub(crate) struct Lowerer {
    pub(crate) prog: Program,
    pub(crate) scopes: Scopes,
    pub(crate) errors: Vec<IrError>,
    /// What each word met so far means, by where it starts. A word is asked about more than once, and by
    /// functions that only look: it means the same each time.
    names: RefCell<BTreeMap<(FileId, u32), NameUse>>,
    of_language: RefCell<BTreeSet<(FileId, u32)>>,
    /// Parameter names, and whether each has a default, of everything that
    /// can be called: known from the syntax, before any type is lowered.
    pub(crate) sigs: std::collections::HashMap<crate::expr::Callee, Vec<(String, bool)>>,
    /// Where each parameter of a declared one is written: a wrong call is told them.
    pub(crate) written: std::collections::HashMap<crate::expr::Callee, Vec<Span>>,
    /// Where `use` looked for libraries, for its errors.
    pub(crate) lib_path: LibPath,
    /// What each module `use`s, and where it says so.
    pub(crate) needs: BTreeMap<ModuleId, Vec<(ModuleId, Span)>>,
    /// Whether what is being lowered is `libs/core`, which may write the forms a program is still refused.
    pub(crate) core: bool,
    /// [`Entry::of_use`] of what is being lowered.
    pub(crate) of_use: Option<FileId>,
    /// The module of each file: a word means what it means where it is written, and a use of a kind mixes two files.
    homes: BTreeMap<FileId, ModuleId>,
    /// Where a template calls what the check stage answers.
    pub(crate) natives: BTreeMap<(FileId, u32), Native>,
    /// Where the bodies and guards of the program raise which error, for `raised`.
    pub(crate) raises: Vec<Raise>,
    /// The rules of each rule set. A signature may name a set that is declared after it, so all are known before any
    /// signature is read ([`Lowerer::resolve_rule_sets`]).
    pub(crate) rule_sets: BTreeMap<TypeId, Vec<RuleId>>,
    /// The generic parameters of the declaration being lowered, those of the type it is a member of first.
    pub(crate) generics: Vec<Generic>,
    /// Whether it may write the type of a function: a `fn` may, whose values nobody stores, compares or draws.
    pub(crate) functions: bool,
    /// The type in whose braces it stands.
    pub(crate) owner: Option<TypeId>,
    /// What is wrong in the body that is being lowered, where one mistake does not end it.
    told: Option<Told>,
    /// The declaration whose signature is being lowered, where a type that is wrong does not end it.
    signs: Option<String>,
    /// How many of the errors are such types.
    unknown: usize,
    /// Every declaration is there, and at most a body is wrong, or a type that a signature writes.
    is_whole: bool,
    /// Those of which a part that is wrong is missing, with all behind it.
    unread: Vec<DeclRef>,
}

impl Lowerer {
    fn new(sources: SourceMap, lib_path: LibPath) -> Self {
        let mut prog = Program {
            sources,
            modules: Vec::new(),
            types: Vec::new(),
            consts: Vec::new(),
            states: Vec::new(),
            fns: Vec::new(),
            rules: Vec::new(),
            tests: Vec::new(),
            laws: Vec::new(),
            apps: Vec::new(),
            events: Vec::new(),
            flows: Vec::new(),
            handlers: Vec::new(),
            pretends: Vec::new(),
            notes: Vec::new(),
            kinds: Vec::new(),
            devices: Vec::new(),
            layouts: Vec::new(),
            claims: Vec::new(),
            lambdas: Vec::new(),
            patterns: Vec::new(),
            expansions: Vec::new(),
            members: BTreeMap::new(),
            core: Core { library: core::library([0; 32]), members: CoreTable::default(), ids: CoreIds::default() },
            option_type: TypeId(0),
            result_type: TypeId(1),
            unknown_type: None,
            libraries: Vec::new(),
            names: Vec::new(),
            of_language: BTreeSet::new(),
            expr_count: 0,
        };
        decl::add_core(&mut prog);
        Lowerer {
            prog,
            scopes: Scopes::default(),
            errors: Vec::new(),
            names: RefCell::default(),
            of_language: RefCell::default(),
            sigs: Self::core_sigs(),
            written: std::collections::HashMap::new(),
            lib_path,
            needs: BTreeMap::new(),
            core: false,
            of_use: None,
            homes: BTreeMap::new(),
            natives: BTreeMap::new(),
            raises: Vec::new(),
            rule_sets: BTreeMap::new(),
            generics: Vec::new(),
            functions: false,
            owner: None,
            told: None,
            signs: None,
            unknown: 0,
            is_whole: false,
            unread: Vec::new(),
        }
    }

    fn run(&mut self, files: Vec<(String, String, ast::File)>, libraries: Vec<library::LibSource>, core: &CoreSource) {
        let mut is_said = false;
        for (name, path, file) in files {
            if let Some(part) = name.split('.').find(|part| !is_name(part)) {
                let error = no_module(&path, part);
                self.errors.push(if is_said { error } else { error.with_note(what_is_read()) });
                is_said = true;
                continue;
            }
            if self.prog.modules.iter().any(|m| m.name == name) {
                self.errors.push(IrError::load(format!("two files make module {name}")));
                continue;
            }
            let id = ModuleId(next_id(self.prog.modules.len()));
            self.prog.modules.push(Module::new(id, name, path, Some(Arc::new(file))));
        }
        let modules = self.prog.modules.iter().filter_map(|m| Some((m.id, m.ast.clone()?)));
        let mut trees: Vec<Tree> = modules.map(|(module, file)| Tree::new(module, file, Role::Module)).collect();
        trees.extend(self.library_modules(libraries));
        self.scopes.ensure(self.prog.modules.len());
        if !self.errors.is_empty() {
            return;
        }
        self.homes = trees.iter().map(|t| (t.file.span.file, t.module)).collect();
        self.open_kinds(&mut trees);
        if !self.errors.is_empty() {
            return;
        }
        let entries = self.declare_all(&trees, core);
        self.kinds_of_uses(&trees);
        self.resolve_uses(&trees);
        self.check_use_cycles();
        if !self.errors.is_empty() {
            return;
        }
        self.each(&entries, |lw, e| {
            if let DeclRef::Type(t) = e.d {
                lw.classify_type(t, e.decl);
            }
        });
        self.import_variants();
        if !self.errors.is_empty() {
            return;
        }
        self.resolve_rule_sets(&entries);
        if !self.errors.is_empty() {
            return;
        }
        if !self.signatures(&trees, &entries, core) {
            return;
        }
        if !self.natives.is_empty() {
            self.raises = self.raises_of(&entries);
        }
        for tree in &trees {
            self.read_templates(tree);
            self.read_uses_of_kinds(tree);
        }
        // Core's own come last: an error of the program is told before one of the toolchain.
        self.each(&entries, |lw, e| lw.lower_decl_body(e.d, e.decl));
        self.leave_what_notes_bring();
        let in_bodies = self.errors.len();
        if in_bodies == 0 {
            self.check_app_triggers();
        }
        let before = self.errors.len();
        self.check_decl_cycles();
        let is_in_a_circle = self.errors.len() > before;
        self.find_entry_moves();
        self.find_writers(in_bodies == 0);
        self.is_whole = !is_in_a_circle && (in_bodies > 0 || self.errors.is_empty());
        if self.is_whole {
            self.start_states();
        }
    }

    /// Each use of a kind opened, before anything is declared ([`crate::expand`]).
    fn open_kinds(&mut self, trees: &mut [Tree]) {
        let openings = expand::open(trees, &self.prog.modules, &self.prog.sources);
        for ((t, i), opened) in openings.opened {
            trees[t].opened.insert(i, opened);
        }
        self.prog.expansions = openings.expansions;
        self.natives = openings.natives;
        self.errors.extend(openings.errors);
    }

    /// The kind of each use, now that the kinds are declared.
    fn kinds_of_uses(&mut self, trees: &[Tree]) {
        for (tree, (i, opened)) in trees.iter().flat_map(|t| t.opened.iter().map(move |o| (t, o))) {
            let Some(by) = &opened.kind else { continue };
            let word = &tree.file.decls[*i].kind;
            let mut kinds = self.prog.module(*by).words.kinds.iter().copied();
            let Some(kind) = kinds.find(|k| self.prog.kind(*k).info.name == word.dotted()) else { continue };
            self.prog.expansions[opened.expansion.index()].of = Some(kind);
            self.record(word.span, NameTarget::Decl(DeclRef::Kind(kind)));
        }
    }

    /// The notes of each use that its kind reads: they are on none of the declarations it stands for.
    fn read_uses_of_kinds(&mut self, tree: &Tree) {
        for opened in tree.opened.values() {
            let x = &self.prog.expansions[opened.expansion.index()];
            let name = format!("{}.{}", self.prog.module(x.module).name, x.name);
            for used in &opened.uses {
                let word = used.decl.kind.dotted();
                let read: Vec<ast::Note> = used.read.iter().map(|n| used.decl.notes[*n].clone()).collect();
                let own = &used.decl.notes[..used.own];
                match self.notes_of_use(used.module, &word, &used.decl, &read) {
                    // What a template writes is the same in every use of its word: a use says what its author wrote.
                    Ok(notes) => {
                        let notes = notes.into_iter().filter(|n| own.iter().any(|o| o.span == n.span));
                        self.prog.expansions[opened.expansion.index()].notes.extend(notes);
                    }
                    Err(e) => self.err(e.in_decl(&name)),
                }
            }
        }
    }

    /// Pass 2: the modules, then the words, then core.
    fn declare_all<'t>(&mut self, trees: &'t [Tree], core: &'t CoreSource) -> Vec<Entry<'t>> {
        let (modules, words): (Vec<&Tree>, Vec<&Tree>) = trees.iter().partition(|t| t.is == Role::Module);
        let mut out = Vec::new();
        for tree in modules {
            out.extend(self.declare_module(tree));
        }
        let (first_type, first_fn) = (next_id(self.prog.types.len()), next_id(self.prog.fns.len()));
        for tree in words {
            out.extend(self.declare_words(tree));
        }
        out.extend(self.declare_core(core));
        let ids = &mut self.prog.core.ids;
        (ids.first_type, ids.first_fn) = (TypeId(first_type), FnId(first_fn));
        out
    }

    /// Pass 6. Whether every signature is there; at most a type that one writes is wrong ([`Program::unknown_type`]).
    fn signatures(&mut self, trees: &[Tree], entries: &[Entry<'_>], core: &CoreSource) -> bool {
        let of = |pick: &dyn Fn(DeclRef) -> bool| entries.iter().filter(|e| pick(e.d)).copied().collect::<Vec<_>>();
        let is_type = |d| matches!(d, DeclRef::Type(_));
        let is_word = |d| matches!(d, DeclRef::Note(_) | DeclRef::Handler(_));
        // First, because a default may call one.
        self.core_members(core);
        let (layouts, types): (Vec<_>, Vec<_>) =
            of(&is_type).into_iter().partition(|e| matches!(e.d, DeclRef::Type(t) if self.prog.layout_of(t).is_some()));
        self.each(&types, |lw, e| lw.lower_signature(e.d, e.decl));
        self.cut_alias_cycles();
        // What a layout and a word take is read off the types, and what a flow and an app take off those two: what is wrong
        // is not told again for each.
        let is_typed = self.errors.is_empty();
        if is_typed {
            self.each(&layouts, |lw, e| lw.lower_signature(e.d, e.decl));
        }
        if self.errors.is_empty() {
            self.place_layouts();
        }
        let mut is_whole = is_typed || layouts.is_empty();
        is_whole &= self.read_off_types(|lw| {
            // An operation of a handler may have a parameter with a note on it.
            for is_kind in [|d| matches!(d, DeclRef::Note(_)), |d| matches!(d, DeclRef::Handler(_))] {
                lw.each(&of(&is_kind), |lw, e| lw.lower_signature(e.d, e.decl));
            }
            for tree in trees.iter().filter(|t| t.is == Role::Vocabulary) {
                lw.check_shape(tree).unwrap_or_else(|e| lw.err(e));
            }
        });
        let is_read_off = |d| matches!(d, DeclRef::Flow(_) | DeclRef::App(_));
        self.each(&of(&|d| !(is_type(d) || is_word(d) || is_read_off(d))), |lw, e| lw.lower_signature(e.d, e.decl));
        is_whole &= self.read_off_types(|lw| {
            lw.each(&of(&is_read_off), |lw, e| lw.lower_signature(e.d, e.decl));
        });
        is_whole &= self.read_off_types(|lw| {
            lw.own_pretends();
            lw.each(&of(&is_word), |lw, e| lw.lower_meaning(e.d, e.decl));
            for e in entries {
                if let DeclRef::Note(n) = e.d {
                    lw.prog.notes[n.index()].repeats = lw.may_repeat(e.d, e.decl);
                }
            }
        });
        is_whole
    }

    /// Does `f` where at most types that signatures write are wrong. Whether nothing else is: what `f` says beside such a
    /// type may follow from it, and is not told.
    fn read_off_types(&mut self, f: impl FnOnce(&mut Self)) -> bool {
        let before = self.errors.len();
        if before > self.unknown {
            return false;
        }
        f(self);
        let is_right = self.errors.len() == self.unknown;
        if before > 0 {
            self.errors.truncate(before);
        }
        is_right
    }

    /// `f` for each, where one of core is lowered as core.
    fn each<'t>(&mut self, entries: &[Entry<'t>], mut f: impl FnMut(&mut Self, &Entry<'t>)) {
        for e in entries {
            self.core = self.decl_module(e.d) == CORE;
            // `declare` has refused those that are none.
            self.generics = self.generics_in(e.d, e.decl).unwrap_or_default();
            self.functions = matches!(e.d, DeclRef::Fn(_));
            self.of_use = e.of_use;
            self.owner = self.prog.info(e.d).owner;
            f(self, e);
        }
        self.core = false;
        self.functions = false;
        self.generics.clear();
        self.of_use = None;
        self.owner = None;
    }

    fn core_sigs() -> std::collections::HashMap<crate::expr::Callee, Vec<(String, bool)>> {
        let mut m = std::collections::HashMap::new();
        m.insert(crate::expr::Callee::Variant(TypeId(0), SOME_TAG), vec![("value".to_string(), false)]);
        m.insert(crate::expr::Callee::Variant(TypeId(1), OK_TAG), vec![("value".to_string(), false)]);
        m.insert(crate::expr::Callee::Variant(TypeId(1), ERR_TAG), vec![("error".to_string(), false)]);
        m
    }

    pub(crate) fn err(&mut self, e: IrError) {
        self.errors.push(e);
    }
}
