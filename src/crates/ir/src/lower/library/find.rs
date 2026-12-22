//! Finding `libs/<name>/` for every `use` that names a library, and parsing its files.

use crate::error::IrError;
use crate::library::LibPath;
use crate::lower::core::is_core;
use spec_lang_syntax::ast;
use spec_lang_syntax::{SourceFile, SourceMap, parse_all};
use spec_lang_wire::Sha256;
use std::path::PathBuf;

/// A library's files, parsed.
pub(crate) struct LibSource {
    pub(crate) name: String,
    pub(crate) dir: PathBuf,
    pub(crate) vocab: Option<ast::File>,
    pub(crate) pretend: Option<ast::File>,
    /// The module name of its `contract.slg`, when that declares anything.
    pub(crate) contract: Option<String>,
    pub(crate) hash: [u8; 32],
}

/// Every library the files `use`, transitively, in the order a library's own
/// `use` items need: a library comes after those it names. A `use` whose path starts
/// with no module of the project is of a library, `use cli;` and `use cli.out;`; inside a
/// library, any `use` is. A name the search path does not have is left for
/// `use` resolution to report. Contracts that declare something are added to
/// `files` as modules.
pub(crate) fn find_libraries(
    files: &mut Vec<(String, String, ast::File)>,
    map: &mut SourceMap,
    libs: &LibPath,
) -> Result<Vec<LibSource>, Vec<IrError>> {
    let modules: Vec<String> = files.iter().map(|(n, _, _)| n.clone()).collect();
    let of_project = |u: &ast::Use| {
        let path = u.path.dotted();
        modules.iter().any(|m| path == *m || path.strip_prefix(m.as_str()).is_some_and(|rest| rest.starts_with('.')))
    };
    let uses = files.iter().flat_map(|(_, _, f)| &f.uses).filter(|u| !of_project(u));
    let wanted: Vec<String> = uses.filter_map(|u| Some(u.path.segments.first()?.name.clone())).collect();
    let mut finder =
        Finder { libs, map, contracts: Vec::new(), found: Vec::new(), open: Vec::new(), errors: Vec::new() };
    wanted.iter().for_each(|name| finder.load(name));
    let Finder { contracts, found, errors, .. } = finder;
    files.extend(contracts);
    if errors.is_empty() { Ok(found) } else { Err(errors) }
}

struct Finder<'a> {
    libs: &'a LibPath,
    map: &'a mut SourceMap,
    contracts: Vec<(String, String, ast::File)>,
    found: Vec<LibSource>,
    /// Those whose own libraries are being loaded. That they need each other is said when `use` is resolved.
    open: Vec<String>,
    errors: Vec<IrError>,
}

impl Finder<'_> {
    fn load(&mut self, name: &str) {
        if is_core(name) || self.found.iter().any(|l| l.name == name) || self.open.iter().any(|o| o == name) {
            return;
        }
        let Some(dir) = self.libs.find(name) else { return };
        self.open.push(name.to_string());
        let mut hash = Sha256::new();
        let [vocab, pretend, contract] = ["vocab.slg", "pretend.slg", "contract.slg"].map(|file| {
            let path = dir.join(file);
            self.libs.is_file(&path).then(|| self.parse(file, &path, &mut hash)).flatten()
        });
        let uses = [&vocab, &contract].into_iter().flatten().flat_map(|f| &f.uses);
        let needs: Vec<String> = uses.filter_map(|u| Some(u.path.segments.first()?.name.clone())).collect();
        needs.iter().for_each(|n| self.load(n));
        self.open.retain(|o| o != name);
        let contract = contract.filter(|c| !c.decls.is_empty()).map(|c| {
            self.contracts.push((name.to_string(), dir.join("contract.slg").display().to_string(), c));
            name.to_string()
        });
        self.found.push(LibSource { name: name.to_string(), dir, vocab, pretend, contract, hash: hash.finish() });
    }

    fn parse(&mut self, file: &str, path: &std::path::Path, hash: &mut Sha256) -> Option<ast::File> {
        let text = match self.libs.read(path) {
            Ok(text) => text,
            Err(f) => {
                self.errors.extend(f.errors);
                return None;
            }
        };
        hash.part(file.as_bytes());
        hash.part(text.as_bytes());
        let id = self.map.add(SourceFile::new(path.display().to_string(), text.clone(), 1));
        let (tree, wrong) = parse_all(id, &text);
        self.errors.extend(wrong.iter().map(IrError::syntax));
        wrong.is_empty().then_some(tree)
    }
}

/// Where a library was looked for, for a `use` that found nothing.
pub(crate) fn searched(libs: &LibPath) -> String {
    libs.dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", ")
}
