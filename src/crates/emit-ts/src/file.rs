//! One TypeScript file being printed: its imports, gathered as names are used, its lines, and which declaration each
//! comes from. Lines are not indented: `crate::layout` lays the file out.

use crate::names::relative;
use spec_lang_emit::marks::{Mark, Marks};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
struct Import {
    namespace: Option<String>,
    /// The namespace is read as a value somewhere, not only named in types.
    namespace_value: bool,
    values: BTreeSet<String>,
    types: BTreeSet<String>,
}

/// A file printed and not yet laid out.
#[derive(Debug)]
pub struct Printed {
    /// Relative to the project root.
    pub path: String,
    pub text: String,
    pub marks: Marks,
}

#[derive(Debug)]
pub struct TsFile {
    path: String,
    /// The first line: what the file is generated from.
    header: String,
    imports: BTreeMap<String, Import>,
    lines: Vec<String>,
    marks: Marks,
}

impl TsFile {
    pub fn new(path: impl Into<String>, header: impl Into<String>) -> Self {
        TsFile {
            path: path.into(),
            header: header.into(),
            imports: BTreeMap::new(),
            lines: Vec::new(),
            marks: Marks::new(),
        }
    }

    // ---- imports ----

    /// `import * as alias from "<to>"`; `to` is a path in the project.
    pub fn namespace(&mut self, to: &str, alias: &str) {
        let import = self.import(to);
        import.namespace = Some(alias.to_string());
        import.namespace_value = true;
    }

    /// `import type * as alias from "<to>"`, unless the namespace is also read as a value.
    pub fn namespace_type(&mut self, to: &str, alias: &str) {
        self.import(to).namespace = Some(alias.to_string());
    }

    /// `import { name } from "<to>"`.
    pub fn value(&mut self, to: &str, name: &str) {
        self.import(to).values.insert(name.to_string());
    }

    /// `import type { name } from "<to>"`.
    pub fn type_only(&mut self, to: &str, name: &str) {
        self.import(to).types.insert(name.to_string());
    }

    fn import(&mut self, to: &str) -> &mut Import {
        self.imports.entry(relative(&self.path, to)).or_default()
    }

    // ---- lines ----

    pub fn line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// An empty line, unless one is there.
    pub fn blank(&mut self) {
        if self.lines.last().is_some_and(|l| !l.is_empty()) {
            self.lines.push(String::new());
        }
    }

    /// How many lines there are: where a later [`TsFile::mark`] starts.
    pub fn position(&self) -> usize {
        self.lines.len()
    }

    /// Says that every line since `from` comes from `mark`.
    pub fn mark(&mut self, mark: Mark, from: usize) {
        let text = self.lines.split_off(from.min(self.lines.len())).join("\n");
        let marked = self.marks.around(mark, &text);
        self.lines.push(marked);
    }

    /// `text` with a mark around it, to be printed in this file.
    pub fn marked(&mut self, mark: Mark, text: &str) -> String {
        self.marks.around(mark, text)
    }

    /// The file: header, imports in the order the project's formatter keeps them, then the lines.
    pub fn finish(self) -> Printed {
        let mut out: Vec<String> = self.header.lines().map(|l| format!("// {l}")).collect();
        out.push(String::new());
        let mut imports: Vec<(&String, &Import)> = self.imports.iter().collect();
        imports.sort_by_key(|(path, _)| import_rank(path));
        out.extend(imports.iter().flat_map(|(path, import)| import.lines(path)));
        out.push(String::new());
        out.extend(self.lines);
        Printed { path: self.path, text: out.join("\n") + "\n", marks: self.marks }
    }
}

impl Import {
    fn lines(&self, path: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(alias) = &self.namespace {
            let import = if self.namespace_value { "import" } else { "import type" };
            out.push(format!("{import} * as {alias} from \"{path}\";"));
        }
        let types = self.types.difference(&self.values).map(|t| (t, true));
        let mut names: Vec<(&String, bool)> = self.values.iter().map(|v| (v, false)).chain(types).collect();
        if !names.is_empty() {
            names.sort_by(|a, b| natural(a.0, b.0));
            let only_types = self.values.is_empty();
            let name = |(n, is_type): (&String, bool)| {
                if is_type && !only_types { format!("type {n}") } else { n.clone() }
            };
            let list: Vec<String> = names.into_iter().map(name).collect();
            let import = if only_types { "import type" } else { "import" };
            out.push(format!("{import} {{ {} }} from \"{path}\";", list.join(", ")));
        }
        out
    }
}

/// Farther paths before nearer ones, then by name: the formatter's order.
fn import_rank(path: &str) -> (usize, String) {
    (usize::MAX - path.matches("../").count(), path.to_string())
}

/// Names compared as the formatter sorts them: letter by letter, the upper case of a letter before its lower case.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(String, bool)> {
        s.chars().map(|c| (c.to_lowercase().to_string(), c.is_lowercase())).collect()
    };
    key(a).cmp(&key(b))
}
