//! The files of a printed project, and where in the source a declaration is.

use spec_lang_diag::{Diag, Severity};
use spec_lang_lir::{Lir, OutFile};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;
use std::path::Path;

/// A project's files by path. Two at one path are an error, never a quiet overwrite.
#[derive(Debug, Default)]
pub struct Project {
    files: BTreeMap<String, OutFile>,
    twice: Vec<String>,
}

impl Project {
    pub fn new() -> Project {
        Project::default()
    }

    pub fn add(&mut self, file: OutFile) {
        let path = file.path.clone();
        if self.files.insert(path.clone(), file).is_some() {
            self.twice.push(path);
        }
    }

    pub fn text(&mut self, path: impl Into<String>, text: impl Into<String>) {
        self.add(OutFile::new(path, text.into(), false));
    }

    /// A file the project runs: `bin/test`.
    pub fn script(&mut self, path: impl Into<String>, text: impl Into<String>) {
        self.add(OutFile::new(path, text.into(), true));
    }

    /// The files so far, in path order: what a build file or a provenance file lists.
    pub fn files(&self) -> impl Iterator<Item = &OutFile> {
        self.files.values()
    }

    /// Every file, in path order.
    pub fn finish(self) -> Result<Vec<OutFile>, Vec<Diag>> {
        if self.twice.is_empty() {
            return Ok(self.files.into_values().collect());
        }
        let twice = |p: String| Diag::new(Severity::Error, "E-UNSUPPORTED", format!("two printed files at `{p}`"));
        Err(self.twice.into_iter().map(twice).collect())
    }
}

impl Extend<OutFile> for Project {
    fn extend<I: IntoIterator<Item = OutFile>>(&mut self, files: I) {
        files.into_iter().for_each(|f| self.add(f));
    }
}

/// Where a span starts, as `todo/board.slg:16`: the same wherever the build ran and however the project was named. A
/// module's path is the one its name gives; a library's file is under the library's name.
pub fn location(lir: &Lir, span: Span) -> String {
    let at = lir.sources.location(span);
    format!("{}:{}", source_path(lir, &at.path), at.line)
}

/// With `/` between its parts, on Windows too, whose paths have `\`: scripts/release/wsl.sh compares what is printed there.
fn source_path(lir: &Lir, path: &str) -> String {
    let at = Path::new(path);
    let in_library = |l: &spec_lang_lir::Library| {
        let rest = at.strip_prefix(l.from.path(&l.name)).ok()?.iter().map(|part| part.to_string_lossy());
        Some(std::iter::once(l.name.as_str().into()).chain(rest).collect::<Vec<_>>().join("/"))
    };
    let of_module = |m: &spec_lang_lir::Module| {
        let named = format!("{}.slg", m.name.replace('.', "/"));
        (m.path == path && at.ends_with(&named)).then_some(named)
    };
    let file_name = || at.file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned());
    lir.libraries
        .iter()
        .find_map(in_library)
        .or_else(|| lir.modules.iter().find_map(of_module))
        .unwrap_or_else(file_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_in_path_order_and_never_twice() {
        let mut p = Project::new();
        p.text("src/b", "b");
        p.script("bin/test", "#!");
        let files = p.finish().map(|fs| fs.into_iter().map(|f| (f.path, f.executable)).collect::<Vec<_>>());
        assert_eq!(files, Ok(vec![("bin/test".into(), true), ("src/b".into(), false)]));

        let mut p = Project::new();
        p.text("a", "1");
        p.text("a", "2");
        assert_eq!(p.finish().map_err(|ds| ds.len()), Err(1));
    }
}
