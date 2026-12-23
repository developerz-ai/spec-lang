//! A use of a kind that a library or a module declares becomes the declarations it stands for: `error Taken(seat: Int)`
//! a type, two constants and a function. It happens before anything is declared, so behind it nothing knows a kind.
//!
//! What a kind stands for is a template: its children, declarations in the one grammar, with names for the parts of a
//! use ([`fold`]). It has no loop and calls nothing, so it ends, and is as long as its template and its use.
//!
//! **A name belongs to the file it is written in.** One in the template means what it means in the library, one of the
//! use what it means in the program: neither sees the other's. Each part keeps its span, which has the file.
//!
//! A child named `this` is what the use declares, `Taken`. Any other has a role, and is `Taken.status`.

mod fold;
mod list;
mod reach;
mod template;

use self::fold::Opening;
use self::reach::Reach;
use self::template::Template;
pub(crate) use self::template::article;
use crate::error::IrError;
use crate::ids::*;
use crate::lower::cx::R;
use crate::lower::{Tree, nearest};
use crate::native::Native;
use crate::program::*;
use spec_lang_syntax::ast::{self, Body, Tail};
use spec_lang_syntax::{FileId, SourceMap, Span};
use std::collections::BTreeMap;

/// The kinds of the language. Any other is a word.
pub const CORE_KINDS: [&str; 14] =
    ["type", "const", "state", "fn", "rule", "task", "event", "flow", "test", "law", "app", "note", "kind", "handler"];

/// The declarations that one use stands for.
#[derive(Debug)]
pub(crate) struct Opened {
    pub(crate) expansion: ExpansionId,
    /// The module that declares its kind.
    pub(crate) by: ModuleId,
    /// Each with its role, `""` for the one named as the use.
    pub(crate) parts: Vec<(String, ast::Decl)>,
    /// Which notes of the use its kind reads, by their places. The others are on the part named as the use.
    pub(crate) read: Vec<usize>,
}

/// Every use of a kind in `trees`, by the tree and by its place in it.
#[derive(Debug, Default)]
pub(crate) struct Openings {
    pub(crate) opened: BTreeMap<(usize, usize), Opened>,
    pub(crate) expansions: Vec<Expansion>,
    /// Where a template calls what the check stage answers.
    pub(crate) natives: BTreeMap<(FileId, u32), Native>,
    pub(crate) errors: Vec<IrError>,
}

/// The kinds and notes that the files declare, as the text has them.
pub(crate) struct Words<'t> {
    modules: &'t [Module],
    sources: &'t SourceMap,
    reach: Reach<'t>,
    kinds: Named<'t, Template<'t>>,
    notes: Named<'t, &'t ast::Decl>,
    /// What is `foreign expand "given"` or `foreign check "raised"`, a note or a function.
    natives: Named<'t, Native>,
}

/// What each module declares, by its name.
struct Named<'t, T>(BTreeMap<ModuleId, BTreeMap<&'t str, T>>);

impl<'t, T> Named<'t, T> {
    fn insert(&mut self, m: ModuleId, name: &'t str, it: T) {
        self.0.entry(m).or_default().insert(name, it);
    }

    fn get(&self, m: ModuleId, name: &str) -> Option<&T> {
        self.0.get(&m)?.get(name)
    }
}

/// Open every use of a kind.
pub(crate) fn open(trees: &[Tree], modules: &[Module], sources: &SourceMap) -> Openings {
    let mut out = Openings::default();
    let words = Words::read(trees, modules, sources, &mut out.errors);
    for (t, tree) in trees.iter().enumerate() {
        for (i, decl) in tree.file.decls.iter().enumerate() {
            match words.open(tree.module, decl) {
                Ok(None) => {}
                Ok(Some((template, opening))) => {
                    let expansion = ExpansionId(next_id(out.expansions.len()));
                    let by = &modules[template.module.index()];
                    out.expansions.push(Expansion {
                        // Its place in the table is known when it is declared.
                        of: DeclRef::Kind(KindId(0)),
                        library: by.library.clone().unwrap_or_else(|| by.name.clone()),
                        word: template.name().to_string(),
                        module: tree.module,
                        name: decl.name.name.clone(),
                        site: decl.span,
                        name_span: decl.name.span,
                        parts: Vec::new(),
                        notes: Vec::new(),
                    });
                    out.natives.extend(opening.natives.into_iter().map(|(at, native)| ((at.file, at.lo), native)));
                    out.opened.insert(
                        (t, i),
                        Opened { expansion, by: template.module, parts: opening.parts, read: opening.read },
                    );
                }
                Err(e) => {
                    let name = format!("{}.{}", modules[tree.module.index()].name, decl.name.name);
                    out.errors.push(e.in_decl(&name));
                }
            }
        }
    }
    out
}

/// What [`Words::open`] makes of one use.
struct Parts {
    parts: Vec<(String, ast::Decl)>,
    read: Vec<usize>,
    natives: Vec<(Span, Native)>,
}

impl<'t> Words<'t> {
    fn read(trees: &'t [Tree], modules: &'t [Module], sources: &'t SourceMap, errors: &mut Vec<IrError>) -> Self {
        let mut words = Words {
            modules,
            sources,
            reach: Reach::of(trees, modules),
            kinds: Named(BTreeMap::new()),
            notes: Named(BTreeMap::new()),
            natives: Named(BTreeMap::new()),
        };
        for tree in trees {
            for decl in &tree.file.decls {
                let name = decl.name.name.as_str();
                match decl.kind.dotted().as_str() {
                    "kind" => match Template::read(tree.module, decl, sources) {
                        Ok(template) => words.kinds.insert(tree.module, name, template),
                        Err(e) => errors.push(e),
                    },
                    "note" => words.notes.insert(tree.module, name, decl),
                    _ => {}
                }
                if let Some(native) = native_of(decl) {
                    words.natives.insert(tree.module, name, native);
                }
            }
        }
        words
    }

    /// What `decl`, in module `m`, stands for; `None` when its kind is of the language, or is no kind.
    fn open(&self, m: ModuleId, decl: &'t ast::Decl) -> R<Option<(&Template<'t>, Parts)>> {
        let kind = decl.kind.dotted();
        if CORE_KINDS.contains(&kind.as_str()) {
            return Ok(None);
        }
        let Some(template) = self.kind(m, &kind, decl.kind.span)? else { return Ok(None) };
        template.fits(decl)?;
        let opening = Opening::new(self, template, m, decl);
        let parts = opening.parts()?;
        Ok(Some((template, parts)))
    }

    /// The kind that `name`, the word at `at`, is in `m`.
    fn kind(&self, m: ModuleId, name: &str, at: Span) -> R<Option<&Template<'t>>> {
        let found: Vec<ModuleId> =
            self.reach.of_word(m, name).filter(|of| self.kinds.get(*of, name).is_some()).collect();
        match found.as_slice() {
            [] if self.kinds.get(m, name).is_some() => {
                let what = format!("`{name}` is declared in this module: a kind is for those who `use` its module");
                Err(IrError::error("E-KIND-LOCAL", at, what))
            }
            [] => Ok(None),
            [one] => Ok(self.kinds.get(*one, name)),
            many => {
                let from: Vec<String> = many.iter().map(|m| format!("`{}`", self.modules[m.index()].name)).collect();
                let what = format!("the kind `{name}` is declared by {}: use one of them here", from.join(" and "));
                Err(IrError::error("E-NAME-AMBIG", at, what))
            }
        }
    }

    /// The note `name` of `m`, or of what it uses, and who declares it.
    fn note(&self, m: ModuleId, name: &str) -> Option<(ModuleId, &'t ast::Decl)> {
        let mut from = std::iter::once(m).chain(self.reach.of_word(m, name));
        from.find_map(|of| Some((of, *self.notes.get(of, name)?)))
    }

    /// The meaning of the toolchain that `name` is in `m`.
    fn native(&self, m: ModuleId, name: &str) -> Option<Native> {
        let mut from = std::iter::once(m).chain(self.reach.of_word(m, name));
        from.find_map(|of| self.natives.get(of, name).copied())
    }
}

/// `foreign expand "given"`: what the toolchain does when it opens a use, or when it checks what came of it.
fn native_of(decl: &ast::Decl) -> Option<Native> {
    let Tail::Body(Body::Foreign { lang, symbol }) = &decl.tail else { return None };
    let native = Native::find(&lang.name, &symbol.raw)?;
    matches!(native, Native::Expand(_) | Native::Check(_)).then_some(native)
}

/// A kind that is neither of the language nor in reach.
pub(crate) fn unknown(decl: &ast::Decl) -> IrError {
    let kind = decl.kind.dotted();
    let what = format!("`{kind}` is neither a core kind nor a kind of a used library");
    let e = IrError::error("E-KIND-UNKNOWN", decl.kind.span, what);
    match nearest(&kind, CORE_KINDS.map(String::from).iter()) {
        Some(near) => e.with_edit(decl.kind.span, near.clone()).with_note(format!("did you mean `{near}`?")),
        None => e,
    }
}
