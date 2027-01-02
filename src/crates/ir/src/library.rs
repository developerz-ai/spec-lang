//! Libraries a program loads: what `use <name>;` adds when no module of the
//! project has that name (decisions 008 and 009).
//!
//! A library is the directory `libs/<name>/`, found on the search path ([`LibPath`]), and one module, `<name>`. The
//! toolchain reads three files of it, of which it has one of the first two, and knows nothing of any library by name:
//!
//! * `vocab.slg`: its words. Notes (`@allows(app) note bin(name: Text);`), triggers (`@allows(on) note cli(command:
//!   Text);`), handlers with their operations (`handler out { rule line(text: Text); test text -> Text; }`), at most one
//!   app shape (`app Game(start: rule, ...)`), the types and functions these are made of, and `use other.word;` to
//!   offer another library's handler, note or kind;
//! * `contract.slg`: ordinary declarations, `foreign` ones among them;
//! * `pretend.slg`: `handler Name(state) = { op -> reply; ... }`, what the engine runs for each operation in tests.
//!
//! A module of a program declares words as a library does, in its one file. Whoever `use`s a library or a module has
//! its words by their bare names.
//!
//! What a note, trigger or app shape means beyond its form belongs to the library's runtime (`real/`), which reads the
//! app as data. What a library declares is in the tables of the program, its words in the module it is
//! ([`crate::Module::words`]).

use crate::ids::ModuleId;
use crate::libfiles;
use crate::load::{LoadFailure, dir_of};
use spec_lang_syntax::{SourceFile, SourceMap};
use spec_lang_wire::shown;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Where `use <name>;` looks for `<name>/`, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibPath {
    /// Directories that hold libraries: `libs/`.
    pub dirs: Vec<PathBuf>,
    /// Files held in memory, by path (`libs/cli/vocab.slg`), read before the
    /// disk: how a host without one gives its libraries.
    pub files: BTreeMap<PathBuf, String>,
    /// Files that the disk has and nobody is to find: what came after the commit that a program is read at.
    pub absent: BTreeSet<PathBuf>,
    /// Behind these, the libraries that are part of the toolchain.
    pub bundled: bool,
}

/// The environment variable that adds library roots: directories that hold
/// `<name>/`, separated like `PATH`.
pub const LIBS_ENV: &str = "SPEC_LANG_LIBS";

impl LibPath {
    /// The files of a library that a program is made of.
    pub const FILES: [&str; 3] = ["vocab.slg", "pretend.slg", "contract.slg"];

    /// The search path for a project at `project` (a directory or a file):
    /// first every `libs/` directory in the project's ancestors, nearest first
    /// (the project's own directory is not searched: its files are modules);
    /// then [`LibPath::from_env`].
    pub fn for_project(project: &Path) -> Self {
        let start = if project.is_file() { dir_of(project) } else { project };
        let absolute = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
        let above = absolute.ancestors().skip(1).map(|dir| dir.join("libs"));
        let mut path = Self::from_env();
        path.dirs = above.filter(|libs| libs.is_dir()).chain(path.dirs).collect();
        path
    }

    /// The search path without a project: each directory of [`LIBS_ENV`], then the toolchain's own.
    pub fn from_env() -> Self {
        let dirs = std::env::var_os(LIBS_ENV).map(|v| std::env::split_paths(&v).collect());
        LibPath { dirs: dirs.unwrap_or_default(), ..Self::bundled() }
    }

    /// The libraries of the toolchain alone: nothing is read from a disk.
    pub fn bundled() -> Self {
        LibPath { bundled: true, ..Self::default() }
    }

    /// Where library `name` is: the first place holding its words, `vocab.slg`, or its declarations, `contract.slg`.
    pub fn find(&self, name: &str) -> Option<LibFrom> {
        let is_library = |from: &LibFrom| ["vocab.slg", "contract.slg"].iter().any(|f| self.has(from, name, f));
        let dirs = self.dirs.iter().map(|d| LibFrom::Dir(d.join(name)));
        dirs.chain(self.bundled.then_some(LibFrom::Bundled)).find(is_library)
    }

    pub(crate) fn has(&self, from: &LibFrom, name: &str, file: &str) -> bool {
        match from {
            LibFrom::Bundled => libfiles::bundled(&format!("{name}/{file}")).is_some(),
            LibFrom::Dir(dir) => {
                let path = dir.join(file);
                self.files.contains_key(&path) || !self.absent.contains(&path) && path.is_file()
            }
        }
    }

    /// The text of a file that a library found here has.
    pub(crate) fn read(&self, from: &LibFrom, name: &str, file: &str) -> Result<String, LoadFailure> {
        let (path, held) = match from {
            LibFrom::Bundled => (Path::new(name).join(file), libfiles::bundled(&format!("{name}/{file}"))),
            LibFrom::Dir(dir) => (dir.join(file), self.files.get(&dir.join(file)).map(String::as_str)),
        };
        held.map_or_else(|| crate::load::read(&path), |text| Ok(text.to_string()))
    }

    /// The text of `file` of library `name`, also of `core`, which no `use` names.
    pub fn text_of(&self, name: &str, file: &str) -> Option<String> {
        if name == "core" {
            return crate::lower::core::FILES.iter().find(|(f, _)| *f == file).map(|(_, text)| text.to_string());
        }
        let from = self.find(name)?;
        self.has(&from, name, file).then(|| self.read(&from, name, file).ok())?
    }

    /// The programs in `tests/` of library `name`, by their paths from where the libraries are. One of the toolchain
    /// has none here: they are no part of what a `use` reads.
    pub fn suite_of(&self, name: &str) -> Vec<(String, String)> {
        let Some(LibFrom::Dir(dir)) = self.find(name) else { return Vec::new() };
        let files = std::fs::read_dir(dir.join("tests")).into_iter().flatten().flatten().map(|entry| entry.path());
        let programs = files.filter(|path| path.extension().is_some_and(|x| x == "slg"));
        let named = programs.filter_map(|path| {
            let file = path.file_name()?.to_string_lossy().into_owned();
            Some((format!("libs/{name}/tests/{file}"), std::fs::read_to_string(path).ok()?))
        });
        let mut suite: Vec<(String, String)> = named.collect();
        suite.sort();
        suite
    }

    /// The names of the libraries that a `use` finds here, by the alphabet. `core` is had without one.
    pub fn names(&self) -> Vec<String> {
        let own = if self.bundled { libfiles::names() } else { Vec::new() };
        let found = self.dirs.iter().filter_map(|dir| std::fs::read_dir(dir).ok()).flatten().flatten();
        let found = found.map(|entry| entry.file_name().to_string_lossy().into_owned());
        let all: std::collections::BTreeSet<String> = own.into_iter().map(str::to_string).chain(found).collect();
        all.into_iter().filter(|name| name != "core" && self.find(name).is_some()).collect()
    }

    /// The places, for a `use` that found nothing.
    pub(crate) fn places(&self) -> String {
        let dirs = self.dirs.iter().map(shown);
        let own = self.bundled.then(|| format!("the toolchain ({})", libfiles::names().join(", ")));
        dirs.chain(own).collect::<Vec<_>>().join(", ")
    }
}

/// One loaded library.
#[derive(Debug)]
pub struct Library {
    pub name: String,
    pub from: LibFrom,
    /// SHA-256 over the name and the text of each of its files, and the hashes of the libraries it uses: all that a word
    /// of it can mean.
    pub hash: [u8; 32],
    /// The module its declarations and its words are in.
    pub module: ModuleId,
}

impl Library {
    /// The directory it is in, as a path of its files begins: for one of the toolchain, `libs/cli`.
    pub fn path(&self) -> String {
        self.from.path(&self.name)
    }
}

/// A library that has the name of one of the toolchain's and is another: `use` takes it, for a directory goes before the
/// toolchain. Whoever has an older copy above the project should hear of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StandIn {
    pub name: String,
    /// The directory it was found in.
    pub from: String,
}

/// Those among the texts of a program that say something else than the toolchain's.
pub fn stand_ins(sources: &SourceMap) -> Vec<StandIn> {
    let own = libfiles::names();
    let of = |f: &SourceFile| {
        let (name, (from, file)) = (f.library.as_deref()?, f.path.rsplit_once('/')?);
        let is_other = own.contains(&name) && libfiles::bundled(&format!("{name}/{file}")) != Some(&f.text);
        is_other.then(|| StandIn { name: name.into(), from: from.into() })
    };
    let all: BTreeSet<StandIn> = sources.files().iter().filter_map(of).collect();
    all.into_iter().collect()
}

/// Where a library's files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibFrom {
    /// In the toolchain.
    Bundled,
    /// In this directory, as found.
    Dir(PathBuf),
}

impl LibFrom {
    pub fn path(&self, name: &str) -> String {
        match self {
            LibFrom::Bundled => format!("libs/{name}"),
            LibFrom::Dir(dir) => shown(dir),
        }
    }
}
