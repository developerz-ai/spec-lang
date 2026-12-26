//! All that a program was read from, for whoever waits for another one: where its files are and may turn up, and which
//! of them say something else than before.

use crate::{Project, Stopped};
use spec_lang_ir::{LibPath, source_dirs};
use spec_lang_wire::shown;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The files of a project and of every library it can `use` from a disk, as they were at one time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    files: BTreeMap<PathBuf, String>,
    pub(crate) libraries: BTreeMap<PathBuf, String>,
    /// Why there are no files of the project.
    trouble: Option<String>,
}

impl Reading {
    /// What `project`, opened at `root`, was read from.
    pub fn of(root: &Path, project: &Result<Project, Stopped>) -> Reading {
        let (files, trouble) = match project {
            Ok(project) => (project.files(), None),
            Err(stopped) => {
                let errors = stopped.errors().iter().map(|d| d.human(stopped.sources()));
                (BTreeMap::new(), Some(errors.collect()))
            }
        };
        let of_libraries = library_dirs(root).into_iter().flat_map(|dir| LibPath::FILES.map(|file| dir.join(file)));
        // One that cannot be read has no text that could be another; loading the program says why.
        let libraries = of_libraries.filter_map(|path| Some((fs::read_to_string(&path).ok()?, path)));
        Reading { files, libraries: libraries.map(|(text, path)| (path, text)).collect(), trouble }
    }

    /// The files that say something else than in `before`, are new or are gone.
    pub fn changed(&self, before: &Reading) -> Vec<String> {
        let (now, then) = (self.all(), before.all());
        let paths: BTreeSet<&PathBuf> = now.keys().chain(then.keys()).copied().collect();
        paths.into_iter().filter(|path| now.get(*path) != then.get(*path)).map(shown).collect()
    }

    fn all(&self) -> BTreeMap<&PathBuf, &String> {
        self.files.iter().chain(&self.libraries).collect()
    }
}

/// Where a file turns up, changes or goes when a program becomes another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// The directories, as absolute paths.
    pub dirs: BTreeSet<PathBuf>,
    /// Those of them below which nothing is but what may belong to the program.
    pub trees: Vec<PathBuf>,
}

impl Places {
    /// Those of the program at `root`, whether there is one or not.
    pub fn of(root: &Path) -> Places {
        let own = source_dirs(root).unwrap_or_default();
        let libraries = LibPath::for_project(root).dirs;
        // A link says what the file says that it leads to.
        let files = own.iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().flatten().map(|entry| entry.path());
        let links = files.filter(|path| path.is_symlink()).filter_map(|path| fs::canonicalize(path).ok());
        let linked: Vec<PathBuf> = links.filter_map(|to| to.parent().map(Path::to_path_buf)).collect();
        let absolute = |dir: PathBuf| std::path::absolute(&dir).unwrap_or(dir);
        let trees: Vec<PathBuf> =
            own.first().filter(|_| root.is_dir()).cloned().into_iter().chain(libraries).map(absolute).collect();
        let mut dirs: BTreeSet<PathBuf> =
            own.into_iter().chain(library_dirs(root)).chain(linked).map(absolute).chain(trees.clone()).collect();
        // A project is put in the place of another as a whole, and one that is not there may come.
        dirs.extend(absolute(root.to_path_buf()).ancestors().skip(1).find(|dir| dir.is_dir()).map(Path::to_path_buf));
        Places { dirs, trees }
    }
}

/// Every directory that is a library of `root`, or may become one.
fn library_dirs(root: &Path) -> Vec<PathBuf> {
    let dirs = LibPath::for_project(root).dirs;
    let inner = dirs.iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().flatten().map(|entry| entry.path());
    inner.filter(|path| path.is_dir()).collect()
}
