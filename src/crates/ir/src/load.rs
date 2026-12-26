//! Finding `.slg` files and naming their modules by path.

use crate::error::IrError;
use crate::ids::DeclRef;
use crate::library::LibPath;
use crate::lower::lower_program;
use crate::program::Program;
use spec_lang_syntax::SourceMap;
use spec_lang_wire::shown;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Loading stopped: the errors, and the sources their spans point into.
#[derive(Debug)]
pub struct LoadFailure {
    pub sources: SourceMap,
    pub errors: Vec<IrError>,
    /// The program, where only bodies are wrong and types that signatures write. Nothing runs it: it says what else is wrong.
    pub rest: Option<Box<Rest>>,
}

/// A program of which some bodies are wrong, or types that signatures write. What is, stands in it as
/// [`crate::Expr::wrong`] and as [`Program::unknown_type`].
#[derive(Debug)]
pub struct Rest {
    pub prog: Program,
    /// Those of which a part is missing, with all behind it: what is there says nothing.
    pub unread: Vec<DeclRef>,
    /// What is wrong, also what a kind writes into more than one declaration: [`LoadFailure::errors`] has it once.
    pub told: Vec<IrError>,
}

impl LoadFailure {
    pub(crate) fn of(sources: SourceMap, errors: Vec<IrError>) -> Self {
        LoadFailure { sources, errors, rest: None }
    }

    fn plain(e: IrError) -> Self {
        LoadFailure::of(SourceMap::new(), vec![e])
    }

    /// One line per error.
    pub fn render(&self) -> String {
        self.errors.iter().map(|e| e.human(&self.sources)).collect::<Vec<_>>().join("\n")
    }
}

/// Load every `.slg` file under `dir` (or the one file `dir` names). A file
/// `a/b.slg` under the directory is module `a.b`; a single file is the module
/// named by its stem. Hidden entries and the directories `out`, `node_modules`
/// and `target` are not read. Libraries come from [`LibPath::for_project`].
pub fn load_project(dir: &Path) -> Result<Program, LoadFailure> {
    load_project_with(dir, &LibPath::for_project(dir))
}

/// [`load_project`] with an explicit library search path.
pub fn load_project_with(dir: &Path, libs: &LibPath) -> Result<Program, LoadFailure> {
    load_texts(dir, &read_project(dir)?, libs)
}

/// The texts of a project, each by its path from the project's directory. A project that is one file is read as a
/// directory with that file alone.
pub type Texts = BTreeMap<PathBuf, String>;

/// Every `.slg` file under `project`, or the one file it names, as it is on disk now.
pub fn read_project(project: &Path) -> Result<Texts, LoadFailure> {
    if project.is_file() {
        let name = PathBuf::from(project.file_name().unwrap_or_default());
        return Ok([(name, read(project)?)].into());
    }
    if !project.is_dir() {
        return Err(LoadFailure::plain(IrError::load(format!("{}: no such file or directory", shown(project)))));
    }
    let mut files = Vec::new();
    walk(project, &mut files).map_err(|e| LoadFailure::plain(IrError::load(format!("{}: {e}", shown(project)))))?;
    files.into_iter().map(|f| Ok((f.strip_prefix(project).unwrap_or(&f).to_path_buf(), read(&f)?))).collect()
}

/// Load the program that `texts` are, as if they were on disk in `project`.
pub fn load_texts(project: &Path, texts: &Texts, libs: &LibPath) -> Result<Program, LoadFailure> {
    if texts.is_empty() {
        let none = IrError::load(format!("{}: no .slg files", shown(project)));
        return Err(LoadFailure::plain(none.with_note("`spec-lang init` begins a project here")));
    }
    let dir = if project.is_file() { project.parent().unwrap_or(project) } else { project };
    let sources = texts.iter().map(|(path, text)| {
        let module = path.with_extension("");
        let names = module.components().map(|c| c.as_os_str().to_string_lossy().into_owned());
        (names.collect::<Vec<_>>().join("."), shown(dir.join(path)), text.clone())
    });
    load_sources_with(sources.collect(), libs)
}

/// Load one file as one module.
pub fn load_file(path: &Path) -> Result<Program, LoadFailure> {
    load_project_with(path, &LibPath::for_project(path))
}

/// Load modules from `(module name, path for messages, text)` triples.
/// Libraries come from [`LibPath::from_env`].
pub fn load_sources(sources: Vec<(String, String, String)>) -> Result<Program, LoadFailure> {
    load_sources_with(sources, &LibPath::from_env())
}

/// [`load_sources`] with an explicit library search path.
pub fn load_sources_with(sources: Vec<(String, String, String)>, libs: &LibPath) -> Result<Program, LoadFailure> {
    lower_program(sources, libs)
}

pub(crate) fn read(path: &Path) -> Result<String, LoadFailure> {
    std::fs::read_to_string(path)
        .map(|t| t.replace("\r\n", "\n"))
        .map_err(|e| LoadFailure::plain(IrError::load(format!("{}: {e}", shown(path)))))
}

/// The directory that a file is in: of `shop.slg` the current one, where [`Path::parent`] has the empty path, which is nowhere.
pub(crate) fn dir_of(file: &Path) -> &Path {
    file.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// Whether [`read_project`] reads the file at this path of a project.
pub fn is_source(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "slg") && !path.iter().any(|name| is_no_source(Path::new(name)))
}

/// The directories of a project that [`read_project`] does not read for their names, hidden ones left out: a module in
/// one is no module.
pub fn not_read(project: &Path) -> std::io::Result<Vec<PathBuf>> {
    fn below(dir: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for e in entries(dir)?.into_iter().filter(|e| e.is_dir() && !is_hidden(e)) {
            if is_no_source(&e) { found.push(e) } else { below(&e, found)? }
        }
        Ok(())
    }
    let mut found = Vec::new();
    if project.is_dir() {
        below(project, &mut found)?;
    }
    Ok(found.into_iter().map(|d| d.strip_prefix(project).map(Path::to_path_buf).unwrap_or(d)).collect())
}

/// The directories in which [`read_project`] looks for the files of a project, its own first; of one file, the one it is
/// in.
pub fn source_dirs(project: &Path) -> std::io::Result<Vec<PathBuf>> {
    fn below(dir: PathBuf, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
        let inner = entries(&dir)?;
        found.push(dir);
        inner.into_iter().filter(|e| !is_no_source(e) && e.is_dir()).try_for_each(|e| below(e, found))
    }
    if project.is_file() {
        // Of `shop.slg` the parent is the empty path.
        return Ok(project.parent().map(|dir| Path::new(".").join(dir)).into_iter().collect());
    }
    let mut found = Vec::new();
    below(project.to_path_buf(), &mut found)?;
    Ok(found)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

/// The directories of what tools wrote.
const OF_TOOLS: [&str; 3] = ["out", "node_modules", "target"];

/// Which files a program is made of, for whoever has one below it that is none of its modules.
pub(crate) fn what_is_read() -> String {
    let [names @ .., last] = OF_TOOLS.map(|dir| format!("`{dir}`"));
    let names = names.join(", ");
    format!(
        "every `.slg` file below the folder of a program is a module of it, but in {names}, {last} and what begins with a dot"
    )
}

/// Whether an entry is hidden, or a directory of what tools wrote: no module of the project.
fn is_no_source(path: &Path) -> bool {
    is_hidden(path) || path.file_name().is_some_and(|n| OF_TOOLS.iter().any(|t| n == *t))
}

fn entries(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    entries.sort();
    Ok(entries)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in entries(dir)?.into_iter().filter(|e| !is_no_source(e)) {
        if e.is_dir() {
            walk(&e, out)?;
        } else if e.extension().is_some_and(|x| x == "slg") {
            out.push(e);
        }
    }
    Ok(())
}
