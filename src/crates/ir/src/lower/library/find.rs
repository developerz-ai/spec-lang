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
    pub(crate) vocab: ast::File,
    pub(crate) pretend: Option<ast::File>,
    /// The module name of its `contract.slg`, when that declares anything.
    pub(crate) contract: Option<String>,
    pub(crate) hash: [u8; 32],
}

/// Every library the files `use`, transitively, in the order a library's own
/// `use` items need: a library comes after those it names. A `use` of one
/// segment that names no module of the project is a library; inside a
/// library, any `use` is. A name the search path does not have is left for
/// `use` resolution to report. Contracts that declare something are added to
/// `files` as modules.
pub(crate) fn find_libraries(
    files: &mut Vec<(String, String, ast::File)>,
    map: &mut SourceMap,
    libs: &LibPath,
) -> Result<Vec<LibSource>, Vec<IrError>> {
    let modules: Vec<String> = files.iter().map(|(n, _, _)| n.clone()).collect();
    let mut wanted: Vec<String> = Vec::new();
    for (_, _, f) in files.iter() {
        for u in &f.uses {
            let name = u.path.dotted();
            if u.path.segments.len() == 1 && !is_core(&name) && !modules.contains(&name) && !wanted.contains(&name) {
                wanted.push(name);
            }
        }
    }
    let mut out: Vec<LibSource> = Vec::new();
    let mut errors = Vec::new();
    let mut visiting: Vec<String> = Vec::new();
    for name in wanted {
        load_one(&name, libs, map, files, &mut out, &mut visiting, &mut errors);
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

#[allow(clippy::too_many_arguments)]
fn load_one(
    name: &str,
    libs: &LibPath,
    map: &mut SourceMap,
    files: &mut Vec<(String, String, ast::File)>,
    out: &mut Vec<LibSource>,
    visiting: &mut Vec<String>,
    errors: &mut Vec<IrError>,
) {
    if is_core(name) || out.iter().any(|l| l.name == name) || visiting.iter().any(|v| v == name) {
        return;
    }
    let Some(dir) = libs.find(name) else { return };
    visiting.push(name.to_string());
    let mut hash = Sha256::new();
    let mut parse = |file: &str, required: bool| -> Option<ast::File> {
        let path = dir.join(file);
        if !required && !libs.is_file(&path) {
            return None;
        }
        let text = match libs.read(&path) {
            Ok(t) => t,
            Err(f) => {
                errors.extend(f.errors);
                return None;
            }
        };
        hash.part(file.as_bytes());
        hash.part(text.as_bytes());
        let id = map.add(SourceFile::new(path.display().to_string(), text.clone(), 1));
        let (tree, wrong) = parse_all(id, &text);
        errors.extend(wrong.iter().map(IrError::syntax));
        wrong.is_empty().then_some(tree)
    };
    let vocab = parse("vocab.slg", true);
    let pretend = parse("pretend.slg", false);
    let contract = parse("contract.slg", false);
    let deps: Vec<String> = [&vocab, &contract]
        .into_iter()
        .flatten()
        .flat_map(|f| f.uses.iter().map(|u| u.path.segments[0].name.clone()))
        .collect();
    for d in deps {
        load_one(&d, libs, map, files, out, visiting, errors);
    }
    visiting.retain(|v| v != name);
    let Some(vocab) = vocab else { return };
    let contract = contract.filter(|c| !c.decls.is_empty()).map(|c| {
        files.push((name.to_string(), dir.join("contract.slg").display().to_string(), c));
        name.to_string()
    });
    out.push(LibSource { name: name.to_string(), dir, vocab, pretend, contract, hash: hash.finish() });
}

/// Where a library was looked for, for a `use` that found nothing.
pub(crate) fn searched(libs: &LibPath) -> String {
    libs.dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", ")
}
