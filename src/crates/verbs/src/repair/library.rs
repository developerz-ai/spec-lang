//! A word that means nothing because the module does not say `use` of the library that has it: `out.line` without
//! `use cli;`. The libraries are asked for the word, and the program with each that has it.

use crate::{Overlay, Project, Stopped};
use spec_lang_diag::{Alternative, Diag, Edit};
use spec_lang_ir::LibPath;
use spec_lang_syntax::ast::{Decl, Tail};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Token, TokenKind};
use spec_lang_syntax::{FileId, SourceFile, SourceMap, Span, parse_all};
use spec_lang_world::parallel::each;

/// Errors that are asked about: a program without its `use` has the same one many times.
const ASKED: usize = 3;

/// Give the words that no module and no used library has the line that brings them.
pub(super) fn advise(project: &Project, edits: &Overlay, stopped: &mut Stopped) {
    let Stopped::Loading { errors, sources, .. } = stopped else { return };
    let codes = ["E-NAME-UNKNOWN", "E-NOTE-UNKNOWN", "E-KIND-UNKNOWN"];
    let is_word = |d: &Diag| codes.contains(&d.code) && d.edits.is_empty();
    let asked: Vec<usize> = (0..errors.len()).filter(|i| is_word(&errors[*i])).take(ASKED).collect();
    let mut trials: Vec<Trial> = Vec::new();
    for i in &asked {
        let Some((at, file)) = errors[*i].span.and_then(|at| Some((at, sources.get(at.file)?))) else { continue };
        let Some(word) = file.text.get(at.lo as usize..at.hi as usize).and_then(first_word) else { continue };
        for library in project.libraries().names().into_iter().filter(|l| has(project.libraries(), l, word)) {
            match trials.iter_mut().find(|t| t.edit.span.file == at.file && t.library == library) {
                Some(known) => known.errors.push(*i),
                None => trials.extend(Trial::of(at.file, file, library, *i)),
            }
        }
    }
    let left = each(&trials, 1, |t| t.left(project, edits, sources));
    let before = errors.clone();
    for i in asked {
        let mends = |(t, left): &(&Trial, &Option<Vec<Diag>>)| {
            t.errors.contains(&i) && left.as_ref().is_some_and(|left| t.mends(&before[i], &before, left))
        };
        let brought: Vec<&Trial> = trials.iter().zip(&left).filter(mends).map(|(t, _)| t).collect();
        let does = |t: &Trial| format!("it comes from the library {}", t.library);
        if let [one] = brought.as_slice() {
            errors[i].edits = vec![one.edit.clone()];
            errors[i].notes.push(does(one));
        } else {
            let option = |t: &&Trial| Alternative { does: does(t), edits: vec![t.edit.clone()], is_guess: false };
            errors[i].alternatives.extend(brought.iter().map(option));
        }
    }
}

/// `out` of `out.line("a")`, `bin` of `@bin("tool")`.
fn first_word(text: &str) -> Option<&str> {
    let text = text.trim_start_matches('@');
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
    text.get(..end).filter(|word| !word.is_empty())
}

/// Whether `use library;` may give `word` a meaning: it is the library, or is declared or offered there.
fn has(libs: &LibPath, library: &str, word: &str) -> bool {
    let is_in = |file: &str| {
        // Most libraries do not even say it.
        let Some(text) = libs.text_of(library, file).filter(|text| text.contains(word)) else { return false };
        let (tree, _) = parse_all(FileId(0), &text);
        let offers = tree.uses.iter().any(|u| u.path.segments.last().is_some_and(|last| last.name == word));
        offers || tree.decls.iter().any(|d| d.name.name == word || has_variant(d, &text, word))
    };
    library == word || ["vocab.slg", "contract.slg"].into_iter().any(is_in)
}

/// Whether the type `d` may have a variant `word`, which a `use` brings with it. A type with members has none.
fn has_variant(d: &Decl, text: &str, word: &str) -> bool {
    let says = |d: &str| {
        let is_word =
            |t: &Token| t.kind == TokenKind::Word && d.get(t.span.lo as usize..t.span.hi as usize) == Some(word);
        lex(FileId(0), d).iter().any(is_word)
    };
    let is_sum = d.kind.dotted() == "type" && matches!(d.tail, Tail::Body(_));
    is_sum && text.get(d.span.lo as usize..d.span.hi as usize).is_some_and(says)
}

/// The program with one `use` more: that of `library`, first in a file.
struct Trial {
    library: String,
    edit: Edit,
    /// Those of the program whose word the library has.
    errors: Vec<usize>,
}

impl Trial {
    /// `None` where the file says so already, or has nothing to put it before.
    fn of(id: FileId, file: &SourceFile, library: String, error: usize) -> Option<Trial> {
        let (tree, _) = parse_all(id, &file.text);
        if tree.uses.iter().any(|u| u.path.dotted() == library) {
            return None;
        }
        let first = tree.uses.first().map(|u| u.span.lo).or(tree.decls.first().map(|d| d.span.lo))?;
        let text = if tree.uses.is_empty() { format!("use {library};\n\n") } else { format!("use {library};\n") };
        Some(Trial { library, edit: Edit { span: Span::new(id, first, first), text }, errors: vec![error] })
    }

    /// The errors that the program has with it. `None`: the file is none of the project's.
    fn left(&self, project: &Project, edits: &Overlay, sources: &SourceMap) -> Option<Vec<Diag>> {
        let file = sources.get(self.edit.span.file)?;
        let mut text = file.text.to_string();
        text.insert_str(self.edit.span.lo as usize, &self.edit.text);
        let mut changed = edits.clone();
        changed.insert(project.path_of(&file.path)?, Some(text));
        Some(project.unloadable(&changed))
    }

    /// Whether `error` is gone, and no name has two meanings instead. Other errors than before are no reason against it: what
    /// has an unknown type is not read any further, so they may have been there all the time.
    fn mends(&self, error: &Diag, before: &[Diag], left: &[Diag]) -> bool {
        // One that has a neighbour of the word is refused for more of the line: where it begins is what stays.
        let is = |d: &Diag, of: &Diag| d.code == of.code && d.span.map(begins) == self.moved(of);
        let clashes =
            |d: &Diag| ["E-NAME-AMBIG", "E-NAME-SHADOW"].contains(&d.code) && !before.iter().any(|b| is(d, b));
        // Without a place in the file nobody can see which error it is.
        error.span.is_some() && !left.iter().any(|d| is(d, error) || clashes(d) || d.span.is_none())
    }

    /// Where `error` begins with the edit made.
    fn moved(&self, error: &Diag) -> Option<(FileId, usize)> {
        let (file, lo) = begins(error.span?);
        let is_behind = file == self.edit.span.file && lo >= self.edit.span.lo as usize;
        Some((file, if is_behind { lo + self.edit.text.len() } else { lo }))
    }
}

fn begins(at: Span) -> (FileId, usize) {
    (at.file, at.lo as usize)
}
