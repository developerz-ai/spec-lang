//! A word that means nothing because the module does not say `use` of the library that has it: `out.line` without
//! `use cli;`. Which library that is, the program is asked with each of them.

use crate::{Overlay, Project, Stopped};
use spec_lang_diag::{Alternative, Diag, Edit};
use spec_lang_syntax::{SourceFile, Span, parse_all};

/// Errors that are asked about: a program without its `use` has the same one many times.
const ASKED: usize = 3;

/// Give the words that no module and no used library has the line that brings them.
pub(super) fn advise(project: &Project, edits: &Overlay, stopped: &mut Stopped) {
    let Stopped::Loading { errors, sources, .. } = stopped else { return };
    // A trigger that nobody declares, `@on(cli("buy"))`, is refused as a form.
    let codes = ["E-NAME-UNKNOWN", "E-NOTE-UNKNOWN", "E-KIND-UNKNOWN", "E-UNSUPPORTED"];
    let is_word = |d: &&mut Diag| codes.contains(&d.code) && d.edits.is_empty();
    for error in errors.iter_mut().filter(is_word).take(ASKED) {
        let Some(file) = error.span.and_then(|at| sources.get(at.file)) else { continue };
        let brings = |name: String| Some((brings(project, edits, file, error, &name)?, name));
        let brought: Vec<(Edit, String)> = project.libraries().names().into_iter().filter_map(brings).collect();
        let does = |name: &str| format!("it comes from the library {name}");
        if let [(edit, name)] = brought.as_slice() {
            error.edits = vec![edit.clone()];
            error.notes.push(does(name));
        } else {
            let option = |(edit, name): (Edit, String)| Alternative { does: does(&name), edits: vec![edit] };
            error.alternatives.extend(brought.into_iter().map(option));
        }
    }
}

/// The edit that puts `use name;` first in the file, when the error is gone with it.
fn brings(project: &Project, edits: &Overlay, file: &SourceFile, error: &Diag, name: &str) -> Option<Edit> {
    let at = error.span?;
    let (tree, _) = parse_all(at.file, &file.text);
    if tree.uses.iter().any(|u| u.path.dotted() == name) {
        return None;
    }
    let first = tree.uses.first().map(|u| u.span.lo).or(tree.decls.first().map(|d| d.span.lo))?;
    let line = if tree.uses.is_empty() { format!("use {name};\n\n") } else { format!("use {name};\n") };
    let mut text = file.text.to_string();
    text.insert_str(first as usize, &line);
    let mut changed = edits.clone();
    changed.insert(project.path_of(&file.path)?, Some(text));
    let moved = Span::new(at.file, at.lo + u32::try_from(line.len()).ok()?, at.hi + u32::try_from(line.len()).ok()?);
    let is_there = match project.load(&changed) {
        Ok(_) => false,
        Err(stopped) => {
            let same = |d: &Diag| d.code == error.code && d.span.is_some_and(|s| (s.lo, s.hi) == (moved.lo, moved.hi));
            // Without a place in the file nobody can see which error it is.
            stopped.errors().iter().any(|d| same(d) || d.span.is_none())
        }
    };
    (!is_there).then(|| Edit { span: Span::new(at.file, first, first), text: line })
}
