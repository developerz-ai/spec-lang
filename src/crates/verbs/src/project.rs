//! A program on disk: its texts, its libraries and its lock file. Loading it
//! has one path, and so has changing it.

use spec_lang_diag::Diag;
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::{LibPath, LoadFailure, Program, Texts, load_texts, read_project};
use spec_lang_ledger::Lock;
use spec_lang_syntax::SourceMap;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Edits that are not on disk: a file's whole new text by its path from the project's directory, `None` where the
/// file is gone.
pub type Overlay = BTreeMap<PathBuf, Option<String>>;

/// The project as it was read.
#[derive(Debug)]
pub struct Project {
    /// The directory of its files and its lock file.
    dir: PathBuf,
    libs: LibPath,
    texts: Texts,
    lock: Lock,
}

/// A program, every name in it resolved.
#[derive(Debug)]
pub struct Loaded {
    pub program: Program,
    moves: Moves,
}

impl Loaded {
    /// What its declarations are called, and their hashes. Each call makes it anew.
    pub fn index(&self) -> Index {
        Index::of(&self.program, &self.moves)
    }

    /// How many files it is, those of its libraries included.
    pub fn files(&self) -> usize {
        // The core library and a library of words alone have none.
        self.program.modules.iter().filter(|m| !m.path.is_empty()).count()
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
    /// Syntax errors hide what else is wrong, so they are reported alone.
    fn loading(LoadFailure { sources, errors }: LoadFailure) -> Self {
        let of_the_text = |d: &Diag| d.code.starts_with("E-PARSE") || d.code == "E-LOAD";
        let (parse, check): (Vec<Diag>, Vec<Diag>) = errors.into_iter().partition(of_the_text);
        let (stage, errors) = if parse.is_empty() { (Stage::Check, check) } else { (Stage::Parse, parse) };
        Stopped::Loading { stage, errors, sources }
    }

    /// An error about a file.
    fn at(path: &Path, why: impl std::fmt::Display) -> Self {
        let errors = vec![Diag::load(format!("{}: {why}", path.display()))];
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
        here.ancestors().find(|dir| dir.join(Lock::FILE).is_file()).unwrap_or(here)
    }

    /// Read a project: a directory, or one `.slg` file.
    pub fn open(root: &Path) -> Result<Project, Stopped> {
        let texts = read_project(root).map_err(Stopped::loading)?;
        let file = root.is_file().then(|| root.parent()).flatten();
        let dir = file.unwrap_or(root).to_path_buf();
        let path = dir.join(Lock::FILE);
        let lock = match fs::read_to_string(&path) {
            Ok(text) => Lock::read(&text).map_err(|why| Stopped::at(&path, why))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Lock::default(),
            Err(e) => return Err(Stopped::at(&path, e)),
        };
        Ok(Project { dir, libs: LibPath::for_project(root), texts, lock })
    }

    /// The program with `edits`.
    pub fn load(&self, edits: &Overlay) -> Result<Loaded, Stopped> {
        let program = load_texts(&self.dir, &edited(&self.texts, edits), &self.libs).map_err(Stopped::loading)?;
        Ok(Loaded { program, moves: Moves::new(self.lock.moves.clone()) })
    }

    /// [`Project::load`], and the program passes the check stage.
    pub fn check(&self, edits: &Overlay) -> Result<Loaded, Stopped> {
        let loaded = self.load(edits)?;
        let errors = spec_lang_check::check(&loaded.program);
        if errors.is_empty() { Ok(loaded) } else { Err(Stopped::Checking { loaded, errors }) }
    }

    /// Write `edits`, all or none; other processes that commit wait meanwhile. A path that leaves the project and a
    /// file that is no longer what was read here are errors, and then nothing is written.
    pub fn commit(&mut self, edits: &Overlay) -> Result<(), Diag> {
        let at = |path: &Path, e: &dyn std::fmt::Display| Diag::load(format!("{}: {e}", self.dir.join(path).display()));
        if let Some(path) = edits.keys().find(|p| !p.components().all(|c| matches!(c, Component::Normal(_)))) {
            return Err(at(path, &"not a path inside the project"));
        }
        let _held = self.hold().map_err(|e| at(Path::new(Lock::FILE), &e))?;
        let mut before = Vec::new();
        for path in edits.keys() {
            let now = on_disk(&self.dir.join(path)).map_err(|e| at(path, &e))?;
            if now.as_ref().map(|text| text.replace("\r\n", "\n")).as_ref() != self.texts.get(path) {
                return Err(at(path, &"changed on disk since it was read"));
            }
            before.push(now);
        }
        for (i, (path, text)) in edits.iter().enumerate() {
            if let Err(e) = put(&self.dir.join(path), text.as_deref()) {
                let written = edits.keys().zip(&before).take(i);
                let lost = written.filter_map(|(path, text)| {
                    put(&self.dir.join(path), text.as_deref())
                        .err()
                        .map(|e| format!("{} is not put back: {e}", path.display()))
                });
                return Err(lost.fold(at(path, &e), Diag::with_note));
            }
        }
        self.texts = edited(&self.texts, edits);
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
        let file = File::open(&path)?;
        file.lock()?;
        Ok(file)
    }
}

fn edited(texts: &Texts, edits: &Overlay) -> Texts {
    let mut texts = texts.clone();
    for (path, text) in edits {
        match text {
            Some(text) => texts.insert(path.clone(), text.clone()),
            None => texts.remove(path),
        };
    }
    texts
}

/// The text of a file as it is; `None` when there is none.
fn on_disk(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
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
