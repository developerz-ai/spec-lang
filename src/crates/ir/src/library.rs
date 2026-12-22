//! Libraries a program loads: what `use <name>;` adds when no module of the
//! project has that name (decisions 008 and 009).
//!
//! A library is the directory `libs/<name>/`, found on the search path ([`LibPath`]), and one module, `<name>`. The
//! toolchain reads three files of it, of which it has one of the first two, and knows nothing of any library by name:
//!
//! * `vocab.slg`: its words. Notes (`@allows(app) note bin(name: Text);`), triggers (`@allows(on) note cli(command:
//!   Text);`), handlers with their operations (`handler out { rule line(text: Text); test text -> Text; }`), at most one
//!   app shape (`app Game(start: rule, ...)`), the types and functions these are made of, and `use other.handler;` to
//!   offer another library's handler;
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
use crate::load::LoadFailure;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where `use <name>;` looks for `libs/<name>/`, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibPath {
    pub dirs: Vec<PathBuf>,
    /// Files held in memory, by path (`libs/cli/vocab.slg`), read before the
    /// disk: how a host without one gives its libraries.
    pub files: BTreeMap<PathBuf, String>,
}

/// The environment variable that adds library roots: directories that hold
/// `<name>/`, separated like `PATH`.
pub const LIBS_ENV: &str = "SPEC_LANG_LIBS";

impl LibPath {
    /// The search path for a project at `project` (a directory or a file):
    /// first every `libs/` directory in the project's ancestors, nearest first
    /// (the project's own directory is not searched: its files are modules);
    /// then each directory of [`LIBS_ENV`]; then [`LibPath::builtin`].
    pub fn for_project(project: &Path) -> Self {
        let start = if project.is_file() { project.parent() } else { Some(project) };
        let mut dirs: Vec<PathBuf> = Vec::new();
        let absolute = start.map(|s| std::fs::canonicalize(s).unwrap_or_else(|_| s.to_path_buf()));
        for dir in absolute.iter().flat_map(|s| s.ancestors().skip(1)) {
            let libs = dir.join("libs");
            if libs.is_dir() {
                dirs.push(libs);
            }
        }
        let mut path = LibPath { dirs, ..Self::default() };
        path.dirs.extend(Self::from_env().dirs);
        path
    }

    /// The search path without a project: [`LIBS_ENV`], then [`LibPath::builtin`].
    pub fn from_env() -> Self {
        let mut dirs: Vec<PathBuf> =
            std::env::var_os(LIBS_ENV).map(|v| std::env::split_paths(&v).collect()).unwrap_or_default();
        dirs.push(Self::builtin());
        LibPath { dirs, ..Self::default() }
    }

    /// The `libs/` of the repository this toolchain was built from.
    /// Temporary: until packages come over git (decision 007), the libraries
    /// travel with the toolchain's checkout.
    pub fn builtin() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs")
    }

    /// The directory of library `name`: the first root holding its words, `name/vocab.slg`, or its declarations,
    /// `name/contract.slg`.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let is_library = |dir: &PathBuf| ["vocab.slg", "contract.slg"].iter().any(|f| self.is_file(&dir.join(f)));
        self.dirs.iter().map(|d| d.join(name)).find(is_library)
    }

    pub(crate) fn is_file(&self, path: &Path) -> bool {
        self.files.contains_key(path) || path.is_file()
    }

    pub(crate) fn read(&self, path: &Path) -> Result<String, LoadFailure> {
        self.files.get(path).map_or_else(|| crate::load::read(path), |text| Ok(text.clone()))
    }
}

/// One loaded library.
#[derive(Debug)]
pub struct Library {
    pub name: String,
    pub from: LibFrom,
    /// SHA-256 over the name and the text of each of its files: all that a word of it can mean.
    pub hash: [u8; 32],
    /// The module its declarations and its words are in.
    pub module: ModuleId,
}

/// Where a library's files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibFrom {
    /// In the toolchain: `libs/core`.
    Bundled,
    /// The directory it was loaded from, as found.
    Dir(PathBuf),
}

impl std::fmt::Display for LibFrom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibFrom::Bundled => write!(f, "libs/core"),
            LibFrom::Dir(dir) => write!(f, "{}", dir.display()),
        }
    }
}
