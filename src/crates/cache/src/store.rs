//! The files: one an entry, on shelves, a bounded number of them.

use spec_lang_ident::{HandleError, Hash, Prefix};
use spec_lang_wire::{Json, sha256, shown};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;
use std::{env, fs};

/// The directory of this form of the files. Another form gets another one.
const FORM: &str = "v1";

/// A box holds this many entries at most: 256 boxes a shelf, the first two digits of a hash each. The oldest leave when
/// it is full, down to [`KEPT`].
const MOST: usize = 64;
const KEPT: usize = 48;

/// What kind of entry, each under its own hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// A check that passed, by its key.
    Passes,
    /// The counterexamples to try first for a check, by its name and its project.
    Open,
    /// A counterexample, by its own hash: what a handle `c:...` names.
    Replays,
    /// What else was worked out, by all it was worked out from ([`crate::Store::kept`]).
    Kept,
    /// The declarations of a project when it was last green, by its directory.
    Green,
    /// Whether a project was red, and that it is green since was told, by its directory.
    Turned,
}

impl Shelf {
    fn dir(self) -> &'static str {
        match self {
            Shelf::Passes => "passes",
            Shelf::Open => "open",
            Shelf::Replays => "replays",
            Shelf::Kept => "kept",
            Shelf::Green => "green",
            Shelf::Turned => "turned",
        }
    }
}

/// Results on disk. Every method may be called from any thread, and any number of processes may have one at the same place.
#[derive(Debug)]
pub struct Cache {
    root: PathBuf,
    /// This binary; `None` when nobody can say which it is.
    build: Option<Hash>,
    damaged: AtomicU32,
    unwritten: Mutex<Option<String>>,
}

/// What went wrong with the files. No result hangs on it: a damaged entry was not used, an unwritten one costs a run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trouble {
    /// Entries that were not what was written there.
    pub damaged: u32,
    /// Why an entry could not be written, the first time.
    pub unwritten: Option<String>,
}

impl Cache {
    /// The user's: `$SPEC_LANG_CACHE`, else `spec-lang` in `$XDG_CACHE_HOME`, else in `~/.cache`, or on Windows in
    /// `%LOCALAPPDATA%`. The error says why there is none.
    pub fn of_user() -> Result<Cache, String> {
        Cache::among(|name| env::var_os(name).filter(|v| !v.is_empty()))
    }

    fn among(var: impl Fn(&str) -> Option<OsString>) -> Result<Cache, String> {
        // A relative `XDG_CACHE_HOME` is to be ignored, says its specification.
        let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let own = var("SPEC_LANG_CACHE").map(PathBuf::from);
        // Only some shells of Windows set `HOME`, and whoever uses two of them has one cache.
        let local = || absolute("LOCALAPPDATA").filter(|_| cfg!(windows));
        let home = || Some(absolute("HOME")?.join(".cache"));
        let shared = || absolute("XDG_CACHE_HOME").or_else(local).or_else(home);
        let dir = own.or_else(|| Some(shared()?.join("spec-lang")));
        let last = if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" };
        dir.map(|d| Cache::at(&d))
            .ok_or_else(|| format!("no SPEC_LANG_CACHE, XDG_CACHE_HOME or {last} says where it is"))
    }

    /// The one in `dir`, which need not exist yet.
    pub fn at(dir: &Path) -> Cache {
        Cache { root: dir.join(FORM), build: build(), damaged: AtomicU32::new(0), unwritten: Mutex::new(None) }
    }

    /// What a result of this binary with this key is kept under. A build system goes by the times of files and can take
    /// an old object for a current one, so [`crate::ENGINE`] alone could name two binaries.
    pub(crate) fn own(&self, key: &Hash) -> Option<Hash> {
        Some(Hash(sha256(&[&self.build?.0, &key.0])))
    }

    /// Another one, in this one's directory.
    pub(crate) fn apart(&self, name: &str) -> Cache {
        Cache::at(&self.root.join(name))
    }

    /// A directory for what `target`'s toolchain builds of the project at `place`: the same at every call, so that it
    /// builds again only what has changed.
    pub fn workshop(&self, place: &Path, target: &str) -> PathBuf {
        let hash = Hash(sha256(&[place.as_os_str().as_encoded_bytes(), target.as_bytes()]));
        self.root.join("work").join(hash.to_string())
    }

    /// The entry of `hash`, as it was written.
    pub fn get(&self, shelf: Shelf, hash: &Hash) -> Option<Json> {
        let path = self.path(shelf, hash);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(_) => return self.damage(),
        };
        opened(shelf, hash, &bytes).or_else(|| {
            // Somebody may have put it right meanwhile, which costs a run and nothing else.
            let _ = fs::remove_file(&path);
            self.damage()
        })
    }

    fn damage<T>(&self) -> Option<T> {
        self.damaged.fetch_add(1, Ordering::Relaxed);
        None
    }

    /// Keep `entry` under `hash`. Where that is not possible, [`Cache::trouble`] says so and the entry is lost.
    pub fn put(&self, shelf: Shelf, hash: &Hash, entry: impl Into<Json>) {
        let written = self.write(&self.path(shelf, hash), &sealed(shelf, hash, &entry.into()));
        if let Err(e) = written {
            let mut unwritten = self.unwritten.lock().unwrap_or_else(PoisonError::into_inner);
            unwritten.get_or_insert_with(|| format!("{}: {e}", shown(&self.root)));
        }
    }

    /// The entry whose hash starts so.
    pub fn find(&self, shelf: Shelf, prefix: &Prefix) -> Result<Json, HandleError> {
        let shelf_dir = self.root.join(shelf.dir()).join(prefix.digits().get(..2).unwrap_or(""));
        let hashes = names(&shelf_dir).into_iter().filter_map(|(name, _)| name.to_str()?.parse::<Hash>().ok());
        let found = prefix.find(hashes.map(|hash| (prefix.space.of(hash), hash)))?;
        let entry = found.first().and_then(|hash| self.get(shelf, hash));
        entry.ok_or_else(|| HandleError::Unknown(prefix.to_string()))
    }

    /// What went wrong since it was opened.
    pub fn trouble(&self) -> Trouble {
        let unwritten = self.unwritten.lock().unwrap_or_else(PoisonError::into_inner).clone();
        Trouble { damaged: self.damaged.load(Ordering::Relaxed), unwritten }
    }

    fn path(&self, shelf: Shelf, hash: &Hash) -> PathBuf {
        let name = hash.to_string();
        self.root.join(shelf.dir()).join(&name[..2]).join(name)
    }

    /// Whoever reads the file sees all of it or none.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = path.parent().unwrap_or(&self.root);
        self.make(dir)?;
        let whole = dir.join(format!(".{}.{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let put = fs::write(&whole, bytes).and_then(|()| fs::rename(&whole, path));
        if put.is_err() {
            // The error that matters is the one of the entry.
            let _ = fs::remove_file(&whole);
        }
        make_room(dir);
        put
    }

    /// Nobody but the user reads what a program of theirs says.
    fn make(&self, dir: &Path) -> io::Result<()> {
        let mut make = fs::DirBuilder::new();
        make.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.create(dir)
    }
}

/// The files of a box, with what a file left by a process that ended half way has too. None where there is no box.
fn names(dir: &Path) -> Vec<(OsString, fs::DirEntry)> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name(), e)).collect()
}

/// Take the oldest files out of a full box. One that another process removes first is gone as well.
fn make_room(dir: &Path) {
    let files = names(dir);
    if files.len() <= MOST {
        return;
    }
    let mut aged: Vec<_> =
        files.into_iter().map(|(name, e)| (e.metadata().and_then(|m| m.modified()).ok(), name)).collect();
    aged.sort();
    let gone = aged.len() - KEPT;
    for (_, name) in aged.into_iter().take(gone) {
        let _ = fs::remove_file(dir.join(name));
    }
}

/// An entry as a file: a line that seals it, then the entry. The seal covers where it lies, so a file that was moved
/// or cut, or has a bit turned, does not open.
fn sealed(shelf: Shelf, hash: &Hash, entry: &Json) -> Vec<u8> {
    let text = entry.to_string();
    format!("{}\n{text}\n", seal(shelf, hash, text.as_bytes())).into_bytes()
}

/// Which file runs here, by its size and the time it was written.
fn build() -> Option<Hash> {
    let file = fs::metadata(env::current_exe().ok()?).ok()?;
    let written = file.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(Hash(sha256(&[crate::ENGINE.as_bytes(), &file.len().to_be_bytes(), &written.as_nanos().to_be_bytes()])))
}

fn opened(shelf: Shelf, hash: &Hash, bytes: &[u8]) -> Option<Json> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (seal_line, entry) = text.strip_suffix('\n')?.split_once('\n')?;
    (seal_line == seal(shelf, hash, entry.as_bytes()).to_string()).then(|| Json::parse(entry).ok())?
}

fn seal(shelf: Shelf, hash: &Hash, text: &[u8]) -> Hash {
    Hash(sha256(&[shelf.dir().as_bytes(), &hash.0, text]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_where_the_user_keeps_such_files() {
        let at = |vars: &[(&str, &str)]| {
            let of = |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| OsString::from(v));
            Cache::among(of).map(|c| shown(&c.root))
        };
        // A path that begins with `/` leaves out the drive there.
        let (x, h, local) = if cfg!(windows) { ("C:/x", "C:/h", "C:/l") } else { ("/x", "/h", "/l") };
        assert_eq!(at(&[("SPEC_LANG_CACHE", "x"), ("HOME", h)]), Ok("x/v1".into()));
        assert_eq!(at(&[("XDG_CACHE_HOME", x), ("HOME", h), ("LOCALAPPDATA", local)]), Ok(format!("{x}/spec-lang/v1")));
        assert_eq!(at(&[("XDG_CACHE_HOME", "x"), ("HOME", h)]), Ok(format!("{h}/.cache/spec-lang/v1")));
        let own = if cfg!(windows) { local.into() } else { format!("{h}/.cache") };
        assert_eq!(at(&[("HOME", h), ("LOCALAPPDATA", local)]), Ok(format!("{own}/spec-lang/v1")));
        assert!(at(&[("HOME", "h")]).unwrap_err().contains("says where it is"));
    }
}
