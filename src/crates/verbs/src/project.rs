//! A program on disk: its texts, its libraries and its lock file. Loading it
//! has one path, and so has changing it.

use crate::reading::Reading;
use crate::{git, members};
use spec_lang_cache::{Store, values};
use spec_lang_check::{CheckFailure, check_forms, check_rest, check_values};
use spec_lang_diag::Diag;
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::{
    LibFrom, LibPath, Library, LoadFailure, Program, Texts, is_source, load_texts, not_read, read_project,
};
use spec_lang_ledger::Lock;
use spec_lang_syntax::SourceMap;
use spec_lang_types::{Checked, Typed};
use spec_lang_wire::shown;
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Edits that are not on disk: a file's whole new text by its path from the project's directory, `None` where the
/// file is gone. The lock file is one of them when a declaration gets another name.
pub type Overlay = BTreeMap<PathBuf, Option<String>>;

/// The project as it was read.
#[derive(Debug)]
pub struct Project {
    /// The directory of its files and its lock file.
    dir: PathBuf,
    /// The one file it is; `None` for all in the directory.
    file: Option<PathBuf>,
    /// Its directories that are not read for their names.
    not_read: Vec<PathBuf>,
    libs: LibPath,
    texts: Texts,
    lock: Lock,
}

/// A program, every name in it resolved; [`Checked`] when it has passed the check stage.
#[derive(Debug)]
pub struct Loaded<P = Program> {
    pub program: P,
    /// The directories of the project that are not read for their names, `out`: what is in them is no part of it.
    pub not_read: Vec<PathBuf>,
    /// The program lowers, so the states read from worlds are among its names.
    pub(crate) names_states: bool,
    moves: Moves,
    index: OnceLock<Index>,
}

impl<P: Borrow<Program>> Loaded<P> {
    /// What its declarations are called, and their hashes. The first call makes it.
    pub fn index(&self) -> &Index {
        self.index.get_or_init(|| Index::of(self.program.borrow(), &self.moves))
    }

    /// How many files it is, those of its libraries included.
    pub fn files(&self) -> usize {
        // The core library and a library of words alone have none.
        self.program.borrow().modules.iter().filter(|m| !m.path.is_empty()).count()
    }
}

/// How far a program came, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Parse,
    Check,
    Test,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Parse => "parse",
            Stage::Check => "check",
            Stage::Test => "test",
        }
    }
}

/// A program with errors: no verb goes on with it.
#[derive(Debug)]
pub enum Stopped {
    /// A file cannot be read, a text is not in the grammar, a name means nothing: there is no program.
    Loading { stage: Stage, errors: Vec<Diag>, sources: SourceMap },
    /// The program breaks a rule of the language.
    Checking { loaded: Loaded, errors: Vec<Diag> },
}

impl Stopped {
    /// Syntax errors hide what else is wrong, so they are reported alone. Beside a body that is wrong stands what the others
    /// are asked.
    fn loading(LoadFailure { sources, mut errors, rest }: LoadFailure) -> Self {
        if let Some(mut rest) = rest {
            let types = members::name_states(&mut rest.prog);
            errors.extend(check_rest(*rest, types));
        }
        let of_the_text = |d: &Diag| d.code.starts_with("E-PARSE") || d.code == "E-LOAD";
        let (parse, check): (Vec<Diag>, Vec<Diag>) = errors.into_iter().partition(of_the_text);
        let (stage, errors) = if parse.is_empty() { (Stage::Check, check) } else { (Stage::Parse, parse) };
        Stopped::Loading { stage, errors, sources }
    }

    /// An error about a file.
    fn at(path: &Path, why: impl std::fmt::Display) -> Self {
        let errors = vec![Diag::load(format!("{}: {why}", shown(path)))];
        Stopped::Loading { stage: Stage::Parse, errors, sources: SourceMap::new() }
    }

    pub fn stage(&self) -> Stage {
        match self {
            Stopped::Loading { stage, .. } => *stage,
            Stopped::Checking { .. } => Stage::Check,
        }
    }

    pub fn errors(&self) -> &[Diag] {
        match self {
            Stopped::Loading { errors, .. } | Stopped::Checking { errors, .. } => errors,
        }
    }

    /// To say more about them.
    pub(crate) fn errors_mut(&mut self) -> &mut [Diag] {
        match self {
            Stopped::Loading { errors, .. } | Stopped::Checking { errors, .. } => errors,
        }
    }

    /// The texts the errors point into.
    pub fn sources(&self) -> &SourceMap {
        match self {
            Stopped::Loading { sources, .. } => sources,
            Stopped::Checking { loaded, .. } => &loaded.program.sources,
        }
    }
}

impl Project {
    /// The project of a command that names none: the nearest directory from `here` up that has a lock file, else `here`.
    pub fn nearest(here: &Path) -> &Path {
        here.ancestors().find(|dir| Project::is_marked(dir)).unwrap_or(here)
    }

    /// Whether a directory says that it is a project.
    pub fn is_marked(dir: &Path) -> bool {
        dir.join(Lock::FILE).is_file()
    }

    /// Read a project: a directory, or one `.slg` file.
    pub fn open(root: &Path) -> Result<Project, Stopped> {
        let file = root.file_name().filter(|_| root.is_file()).map(PathBuf::from);
        let dir = file.as_ref().and(root.parent()).unwrap_or(root).to_path_buf();
        // Nobody commits while the files are read. Where files cannot be locked, nobody commits at all.
        let held = File::open(dir.join(Lock::FILE)).ok();
        held.iter().for_each(|f| drop(f.lock_shared()));
        let texts = read_project(root).map_err(Stopped::loading)?;
        let path = dir.join(Lock::FILE);
        let lock = match on_disk(&path) {
            Ok(Some(text)) => Lock::read(&text).map_err(|why| Stopped::at(&path, why))?,
            Ok(None) => Lock::default(),
            Err(e) => return Err(Stopped::at(&path, e)),
        };
        // One that cannot be looked into holds nothing somebody expects to be read.
        let not_read = not_read(root).unwrap_or_default();
        Ok(Project { dir, file, not_read, libs: LibPath::for_project(root), texts, lock })
    }

    /// The project with its libraries as they were in this reading, whatever is on the disk by now.
    pub fn as_read(mut self, reading: &Reading) -> Project {
        self.libs.files.extend(reading.libraries.clone());
        self
    }

    /// A program that is on no disk.
    pub(crate) fn of_texts(texts: Texts, libs: LibPath) -> Project {
        Project { dir: PathBuf::new(), file: None, not_read: Vec::new(), libs, texts, lock: Lock::default() }
    }

    /// Where its libraries are looked for.
    pub(crate) fn libraries(&self) -> &LibPath {
        &self.libs
    }

    /// There is no source file.
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    /// The text of every file that was read, the lock file too.
    pub(crate) fn files(&self) -> Texts {
        let mut files = self.texts.clone();
        files.insert(PathBuf::from(Lock::FILE), self.lock.to_string());
        files
    }

    /// Where it is on this machine, whatever it was called by.
    pub(crate) fn place(&self) -> PathBuf {
        let path = self.file.as_ref().map_or(self.dir.clone(), |file| self.dir.join(file));
        fs::canonicalize(&path).unwrap_or(path)
    }

    /// The project as the commit `rev` has it, and that commit: its libraries too, but for one of another repository and
    /// those of the toolchain, which are as they are now.
    pub(crate) fn at(&self, rev: &str) -> Result<(Project, String), String> {
        let commit = git::commit(&self.dir, rev)?;
        let wanted = |path: &Path| match &self.file {
            Some(file) => path == file || is_lock(path),
            None => is_lock(path) || is_source(path),
        };
        let mut texts = git::files(&self.dir, &commit, wanted)?;
        let lock = texts.remove(Path::new(Lock::FILE));
        let lock = lock.map_or(Ok(Lock::default()), |text| Lock::read(&text))?;
        let (dir, file, libs) = (self.dir.clone(), self.file.clone(), self.libs_at(&commit)?);
        Ok((Project { dir, file, not_read: Vec::new(), libs, texts, lock }, commit))
    }

    fn libs_at(&self, commit: &str) -> Result<LibPath, String> {
        let mut libs = self.libs.clone();
        for dir in self.libs.dirs.iter().filter(|dir| git::same_repository(&self.dir, dir)) {
            let is_part = |path: &Path| {
                path.components().count() == 2
                    && LibPath::FILES.iter().any(|name| path.file_name() == Some(name.as_ref()))
            };
            // A file that came since was not there to be read.
            let now = fs::read_dir(dir).into_iter().flatten().flatten();
            let now =
                now.flat_map(|entry| LibPath::FILES.map(|name| entry.path().join(name))).filter(|path| path.is_file());
            libs.files.extend(now.map(|path| (path, String::new())));
            let then = git::files(dir, commit, is_part)?;
            libs.files.extend(then.into_iter().map(|(path, text)| (dir.join(path), text)));
        }
        Ok(libs)
    }

    /// The libraries the program uses that are not as `commit` has them. One of another repository is as it is.
    pub(crate) fn libraries_that_differ<'p>(&self, p: &'p Program, commit: &str) -> Vec<&'p str> {
        // One of the toolchain is part of what every key is made of.
        let differs = |from: &LibFrom| match from {
            LibFrom::Dir(dir) => {
                git::same_repository(&self.dir, dir) && git::changed(dir, commit).map_or(true, |all| !all.is_empty())
            }
            LibFrom::Bundled => false,
        };
        p.libraries.iter().filter(|l| differs(&l.from)).map(|l| l.name.as_str()).collect()
    }

    /// The files of the libraries the program uses that are no spec-lang and not as `commit` has them, each with its
    /// library and by its path in that: what runs for a `foreign` body.
    pub(crate) fn foreign_files_that_differ(&self, p: &Program, commit: &str) -> Vec<(String, PathBuf)> {
        let of = |l: &Library| {
            let LibFrom::Dir(dir) = &l.from else { return Vec::new() };
            let changed = git::same_repository(&self.dir, dir).then(|| git::changed(dir, commit).ok()).flatten();
            let foreign = changed.into_iter().flatten().filter(|path| !is_source(path));
            foreign.map(|path| (l.name.clone(), path)).collect::<Vec<_>>()
        };
        p.libraries.iter().flat_map(of).collect()
    }

    /// The files of the program that are not as the last commit has them.
    pub(crate) fn uncommitted(&self) -> Vec<PathBuf> {
        let is_part = |path: &PathBuf| is_source(path) || path.ends_with(Lock::FILE);
        git::changed(&self.dir, "HEAD").unwrap_or_default().into_iter().filter(is_part).collect()
    }

    /// The program with `edits`.
    pub fn load(&self, edits: &Overlay) -> Result<Loaded, Stopped> {
        self.load_typed(edits).map(|(loaded, _)| loaded)
    }

    /// What keeps it from loading; nothing where it loads. The types are not asked.
    pub(crate) fn unloadable(&self, edits: &Overlay) -> Vec<Diag> {
        load_texts(&self.dir, &self.texts(edits), &self.libs).err().map_or_else(Vec::new, |failure| failure.errors)
    }

    /// The same, with what the types of its expressions are and what is wrong with them.
    fn load_typed(&self, edits: &Overlay) -> Result<(Loaded, (Typed, Vec<Diag>)), Stopped> {
        let mut program = load_texts(&self.dir, &self.texts(edits), &self.libs).map_err(Stopped::loading)?;
        let types = members::name_states(&mut program);
        let names_states = types.1.is_empty();
        let lock = self.lock(edits).map_err(|why| Stopped::at(&self.dir.join(Lock::FILE), why))?;
        let not_read = self.not_read.clone();
        let moves = Moves::new(lock.moves);
        Ok((Loaded { program, not_read, names_states, moves, index: OnceLock::new() }, types))
    }

    /// The project as it would be with `edits` on disk.
    pub fn with(&self, edits: &Overlay) -> Result<Project, String> {
        let (dir, file, not_read) = (self.dir.clone(), self.file.clone(), self.not_read.clone());
        Ok(Project { dir, file, not_read, libs: self.libs.clone(), texts: self.texts(edits), lock: self.lock(edits)? })
    }

    /// The texts with `edits`.
    pub(crate) fn texts(&self, edits: &Overlay) -> Texts {
        let mut texts = self.texts.clone();
        for (path, text) in edits.iter().filter(|(path, _)| !is_lock(path)) {
            match text {
                Some(text) => texts.insert(path.clone(), text.clone()),
                None => texts.remove(path),
            };
        }
        texts
    }

    /// The lock file with `edits`.
    pub(crate) fn lock(&self, edits: &Overlay) -> Result<Lock, String> {
        match edits.get(Path::new(Lock::FILE)) {
            Some(text) => text.as_deref().map_or(Ok(Lock::default()), Lock::read),
            None => Ok(self.lock.clone()),
        }
    }

    /// What a file was when it was read; `None` for one that was not there.
    pub(crate) fn on_disk(&self, path: &Path) -> Option<&String> {
        self.texts.get(path)
    }

    /// What a file of the project was when it was read, the lock file too.
    pub(crate) fn disk(&self, path: &Path) -> Option<String> {
        if is_lock(path) { Some(self.lock.to_string()) } else { self.on_disk(path).cloned() }
    }

    /// What a file is with `edits`.
    pub(crate) fn as_it_is(&self, edits: &Overlay, path: &Path) -> Option<String> {
        edits.get(path).map_or_else(|| self.disk(path), Clone::clone)
    }

    /// The directory of its files.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The path in the project of a file by the name a [`SourceMap`] shows it under.
    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        Path::new(name).strip_prefix(shown(&self.dir)).ok().map(Path::to_path_buf)
    }

    /// [`Project::load`], and the program passes the check stage.
    pub fn check(&self, edits: &Overlay) -> Result<Loaded<Checked>, Stopped> {
        self.check_known(edits, &Store::Off)
    }

    /// [`Project::check`]. Where `store` knows that the values of the program are right, they are not worked out again.
    pub fn check_known(&self, edits: &Overlay, store: &Store) -> Result<Loaded<Checked>, Stopped> {
        let (Loaded { program, not_read, names_states, moves, index }, types) = self.load_typed(edits)?;
        let checked = check_forms(program, types).and_then(|program| match store {
            Store::Off | Store::Homeless(_) => check_values(program),
            Store::On(_) | Store::Trials(_) => {
                let index = index.get_or_init(|| Index::of(&program.prog, &moves));
                values(program, index, store)
            }
        });
        match checked {
            Ok(program) => Ok(Loaded { program, not_read, names_states, moves, index }),
            Err(failure) => {
                let CheckFailure { prog: program, errors } = *failure;
                Err(Stopped::Checking { loaded: Loaded { program, not_read, names_states, moves, index }, errors })
            }
        }
    }

    /// Write `edits`, all or none; other processes that commit wait meanwhile. A path that leaves the project and a
    /// file that is no longer what was read here are errors, and then nothing is written.
    pub fn commit(&mut self, edits: &Overlay) -> Result<(), Diag> {
        let at = |path: &Path, e: &dyn std::fmt::Display| Diag::load(format!("{}: {e}", shown(self.dir.join(path))));
        if let Some(path) = edits.keys().find(|p| !p.components().all(|c| matches!(c, Component::Normal(_)))) {
            return Err(at(path, &"not a path inside the project"));
        }
        let lock = self.lock(edits).map_err(|why| at(Path::new(Lock::FILE), &why))?;
        let held = self.hold().map_err(|e| at(Path::new(Lock::FILE), &e))?;
        let mut before = Vec::new();
        for path in edits.keys() {
            // On Windows nobody else reads what is held, not even this process by another handle.
            let now = if is_lock(path) { held_text(&held).map(Some) } else { on_disk(&self.dir.join(path)) };
            let now = now.map_err(|e| at(path, &e))?;
            let is_as_read = if is_lock(path) {
                now.as_deref().map(Lock::read) == Some(Ok(self.lock.clone()))
            } else {
                now.as_ref().map(|text| text.replace("\r\n", "\n")).as_ref() == self.texts.get(path)
            };
            if !is_as_read {
                return Err(at(path, &"changed on disk since it was read"));
            }
            before.push(now);
        }
        let write = |path: &Path, text: Option<&str>| match text {
            Some(text) if is_lock(path) => rewrite(&held, text),
            text => put(&self.dir.join(path), text),
        };
        for (i, (path, text)) in edits.iter().enumerate() {
            if let Err(e) = write(path, text.as_deref()) {
                let written = edits.keys().zip(&before).take(i);
                let lost = written.filter_map(|(path, text)| {
                    write(path, text.as_deref()).err().map(|e| format!("{} is not put back: {e}", shown(path)))
                });
                return Err(lost.fold(at(path, &e), Diag::with_note));
            }
        }
        self.texts = self.texts(edits);
        self.lock = lock;
        Ok(())
    }

    /// The lock file, held against other processes until it is dropped. A project without one gets it here, whole at
    /// once. Nothing may ever replace it by another file: whoever waits for it waits for this one.
    fn hold(&self) -> io::Result<File> {
        let path = self.dir.join(Lock::FILE);
        if !path.is_file() {
            let whole = beside(&path);
            fs::write(&whole, self.lock.to_string())?;
            let made = fs::hard_link(&whole, &path);
            fs::remove_file(&whole)?;
            made.or_else(|e| if e.kind() == io::ErrorKind::AlreadyExists { Ok(()) } else { Err(e) })?;
        }
        let file = File::options().read(true).write(true).open(&path)?;
        file.lock()?;
        Ok(file)
    }
}

fn is_lock(path: &Path) -> bool {
    path == Path::new(Lock::FILE)
}

/// The module a file is, `todo.board` for `todo/board.slg`.
pub(crate) fn module_of(path: &Path) -> String {
    let names = path.with_extension("");
    names.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join(".")
}

/// The file of a module.
pub(crate) fn file_of(module: &str) -> PathBuf {
    PathBuf::from(format!("{}.slg", module.replace('.', "/")))
}

/// The text of a file as it is; `None` when there is none.
fn on_disk(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn held_text(mut held: &File) -> io::Result<String> {
    let mut text = String::new();
    held.seek(io::SeekFrom::Start(0))?;
    held.read_to_string(&mut text)?;
    Ok(text)
}

/// Give the held lock file another text, in its place. Whoever reads it holds it first.
fn rewrite(mut held: &File, text: &str) -> io::Result<()> {
    held.seek(io::SeekFrom::Start(0))?;
    held.write_all(text.as_bytes())?;
    held.set_len(text.len() as u64)
}

/// Make the file hold `text`, or be gone. Whoever reads it sees the old text or the new one, whole.
fn put(path: &Path, text: Option<&str>) -> io::Result<()> {
    let Some(text) = text else {
        return match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let whole = beside(path);
    fs::write(&whole, text)?;
    fs::rename(&whole, path).inspect_err(|_| {
        // The error that matters is the one of the rename.
        let _ = fs::remove_file(&whole);
    })
}

/// Where the new text of `path` is until it takes its place: hidden, so that no loader reads it, and nobody else's.
fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{}.{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
