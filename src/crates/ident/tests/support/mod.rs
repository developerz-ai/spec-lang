//! Small programs, and the tables of what their words mean that no program carries yet.

#![allow(dead_code)]

use spec_lang_ident::names::{NameTarget, NameUse};
use spec_lang_ident::{DeclEntry, Index, Moves};
use spec_lang_ir::{DeclRef, LibPath, Program, load_project, load_sources_with};
use spec_lang_syntax::Span;
use std::path::{Path, PathBuf};

/// A program of modules, each a name and its text, over a library `box` kept in memory.
pub fn program(modules: &[(&str, &str)]) -> Program {
    with_library(modules, "@allows(app) note box(size: 1..=9);\n@uses(ink.write) handler pen { rule dot(); }\n")
}

pub fn with_library(modules: &[(&str, &str)], vocab: &str) -> Program {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    let files = [(PathBuf::from("libs/box/vocab.slg"), vocab.to_string())].into();
    let libs = LibPath { dirs: vec!["libs".into()], files };
    match load_sources_with(sources.collect(), &libs) {
        Ok(p) => p,
        Err(e) => panic!("{}", e.render()),
    }
}

/// A program of one module, `m`.
pub fn module(text: &str) -> Program {
    program(&[("m", text)])
}

pub fn index(p: &Program) -> Index {
    Index::of(p, &Moves::default())
}

/// The entry of `name` in a program of one module, `m`.
pub fn entry(text: &str, name: &str) -> DeclEntry {
    index(&module(text)).by_name(&format!("m.{name}")).unwrap().clone()
}

pub fn decl(p: &Program, name: &str) -> DeclRef {
    p.find_decl(name).unwrap()
}

/// The meaning of words of a program, by the module, the word and which one of these words it is.
pub struct Names<'p> {
    p: &'p Program,
    uses: Vec<NameUse>,
}

impl<'p> Names<'p> {
    pub fn of(p: &'p Program) -> Self {
        Names { p, uses: Vec::new() }
    }

    fn span(&self, module: &str, word: &str, nth: usize) -> Span {
        let decls = &self.p.find_module(module).unwrap().decls;
        let file = self.p.info(decls[0]).span.file;
        let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let text = &self.p.sources.get(file).unwrap().text;
        let whole = |(at, _): &(usize, &str)| {
            !is_word(text[..*at].chars().next_back()) && !is_word(text[at + word.len()..].chars().next())
        };
        let (at, _) = text.match_indices(word).filter(whole).nth(nth).unwrap_or_else(|| panic!("no `{word}` {nth}"));
        Span::new(file, at as u32, (at + word.len()) as u32)
    }

    pub fn is(mut self, module: &str, word: &str, nth: usize, to: NameTarget) -> Self {
        let span = self.span(module, word, nth);
        self.uses.push(NameUse { span, to });
        self
    }

    /// Each of these words is the local that the first of them binds.
    pub fn local(mut self, module: &str, word: &str, nths: &[usize]) -> Self {
        let bound = self.span(module, word, nths[0]);
        for nth in nths {
            self = self.is(module, word, *nth, NameTarget::Local(bound));
        }
        self
    }

    pub fn index(mut self, moves: &Moves) -> Index {
        self.uses.sort_by_key(|u| (u.span.file, u.span.lo));
        Index::with_names(self.p, &self.uses, moves)
    }
}

/// Every program of the corpus and of the proofs of concept, by its directory.
pub fn corpus() -> Vec<(String, PathBuf)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(repo.join("src/corpus"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|d| d.is_dir())
        .chain(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)))
        .collect();
    dirs.sort();
    assert!(dirs.len() > 40, "found only {} programs", dirs.len());
    dirs.into_iter().map(|d| (d.strip_prefix(&repo).unwrap().display().to_string(), d)).collect()
}

pub fn load(dir: &Path) -> Program {
    match load_project(dir) {
        Ok(p) => p,
        Err(e) => panic!("{}", e.render()),
    }
}
