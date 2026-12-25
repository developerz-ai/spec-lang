//! `@store(file(path))`: the world between runs. Load before the rule, one lock around it, an atomic replace
//! after it; a world read is checked like any other (its states' types, their claims, then every law).

pub mod atomic;
pub mod journal;
pub mod json;
pub mod lock;

use crate::rt::Int;
use crate::rt::app::{App, State};
use crate::rt::data::{Data, Shape, Ty};
use crate::rt::law::lawful;
use crate::rt::program::Program;
use std::fmt;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug)]
pub enum StoreError {
    /// The lock was not had within the patience allowed.
    Contended,
    /// The store cannot be read, or what it holds is not a world.
    Unreadable,
    /// A later format than this program knows: its number.
    Later(Int),
    /// The store holds a state the app does not store: another app wrote it, or another version of this one.
    UnknownState(String),
    /// The store lacks a state the app stores.
    NoState(&'static str),
    /// A run of a task lives that began with another body than this program has.
    OtherVersion { run: Int, task: String },
    /// The store or its lock cannot be created or written.
    Unwritable,
    /// The world holds an `Int` beyond what the store carries, or a value nested deeper.
    Full,
}

/// What a user is told after the store's path; `Contended` is an error of the language and has no path.
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = |key: &str| {
            let mut out = String::new();
            json::text(&mut out, key);
            out
        };
        match self {
            StoreError::Contended => f.write_str("Contended"),
            StoreError::Unreadable => f.write_str("unreadable"),
            StoreError::Later(format) => {
                write!(f, "format {format}, and this program knows {FORMAT}: build it with a later spec-lang")
            }
            StoreError::UnknownState(key) => write!(f, "unreadable: unknown state {}", named(key)),
            StoreError::NoState(key) => write!(f, "unreadable: no state {}", named(key)),
            StoreError::OtherVersion { run, task } => {
                write!(f, "run {run} of \"{task}\" was begun by another version of this program, which can finish it")
            }
            StoreError::Unwritable => f.write_str("unwritable"),
            StoreError::Full => f.write_str("full"),
        }
    }
}

/// What tells a file from the one that replaces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    inode: u64,
    written: (i64, i64),
    size: u64,
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn at(path: PathBuf) -> Self {
        Store { path }
    }

    /// The path as configured, for messages.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The lock beside the store, created if missing and never deleted.
    pub fn lock(&self, exclusive: bool, patience: Duration) -> Result<lock::Lock, StoreError> {
        let mode = if exclusive { lock::Mode::Exclusive } else { lock::Mode::Shared };
        self.locked(".lock", mode, patience)
    }

    /// The place of whoever sends the lines of what waits: `<path>.out.lock`.
    pub fn sender(&self, patience: Duration) -> Result<lock::Lock, StoreError> {
        self.locked(".out.lock", lock::Mode::Exclusive, patience)
    }

    /// The place of the process with this number among those that make calls to the outside: `<path>.call.<n>.lock`. `None`
    /// while one that lives has it.
    pub fn maker(&self, number: Int) -> Result<Option<lock::Lock>, StoreError> {
        match self.locked(&format!(".call.{number}.lock"), lock::Mode::Exclusive, Duration::ZERO) {
            Ok(lock) => Ok(Some(lock)),
            Err(StoreError::Contended) => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// The lowest number that nobody has, for as long as its lock is held.
    pub fn new_maker(&self) -> Result<(Int, lock::Lock), StoreError> {
        let mut number = 1;
        loop {
            if let Some(lock) = self.maker(number)? {
                return Ok((number, lock));
            }
            number += 1;
        }
    }

    fn locked(&self, suffix: &str, mode: lock::Mode, patience: Duration) -> Result<lock::Lock, StoreError> {
        lock::acquire(&atomic::sibling(&self.path, suffix), mode, patience).map_err(|e| match e {
            lock::LockError::Contended => StoreError::Contended,
            lock::LockError::Unavailable(_) => StoreError::Unwritable,
        })
    }

    /// The store's bytes; `None` when it does not exist, which is the initial world.
    pub fn bytes(&self) -> Result<Option<Vec<u8>>, StoreError> {
        match fs::read(&self.path) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StoreError::Unreadable),
        }
    }

    /// Which file it is, and when it was written: a replaced store is another one. `None` where there is none.
    pub fn mark(&self) -> Option<Mark> {
        let file = fs::metadata(&self.path).ok()?;
        Some(Mark { inode: file.ino(), written: (file.mtime(), file.mtime_nsec()), size: file.size() })
    }

    pub fn replace(&self, bytes: &[u8]) -> Result<(), StoreError> {
        atomic::replace(&self.path, bytes).map_err(|_| StoreError::Unwritable)
    }
}

/// The states in the order of the store: single values, then collections, each as declared.
pub fn layout(states: &'static [State]) -> Vec<&'static State> {
    let collection = |s: &&State| matches!(s.ty.shape, Shape::List(_) | Shape::Set(_) | Shape::Map(..));
    let (collections, values): (Vec<_>, Vec<_>) = states.iter().partition(collection);
    values.into_iter().chain(collections).collect()
}

/// The members of a document of the format that this runtime knows.
pub fn entries(document: &json::Json) -> Result<&json::Members, StoreError> {
    let members = document.members().ok_or(StoreError::Unreadable)?;
    match json::member(members, "version").and_then(|v| json::decode(v, &VERSION)) {
        Some(Data::Int(FORMAT)) => Ok(members),
        Some(Data::Int(later)) if later > FORMAT => Err(StoreError::Later(later)),
        _ => Err(StoreError::Unreadable),
    }
}

/// The number of the format.
const FORMAT: Int = 1;

static VERSION: Ty = Ty { name: "version", shape: Shape::Int, range: None, wanted: "", admits: |_| true };

/// Whether an object has these states and no others, beside what is there for the store itself: `own`.
pub fn named(layout: &[&'static State], members: &json::Members, own: &[&str]) -> Result<(), StoreError> {
    let unknown = |key: &&String| !own.contains(&key.as_str()) && layout.iter().all(|s| s.key != **key);
    if let Some(key) = members.iter().map(|(key, _)| key).find(unknown) {
        return Err(StoreError::UnknownState(key.clone()));
    }
    match layout.iter().find(|s| json::member(members, s.key).is_none()) {
        Some(s) => Err(StoreError::NoState(s.key)),
        None => Ok(()),
    }
}

/// These states of an object that has them, each of its type.
pub fn values(layout: &[&'static State], members: &json::Members) -> Result<Data, StoreError> {
    let value = |s: &&'static State| {
        let d = json::decode(json::member(members, s.key)?, s.ty)?;
        (s.ty.admits)(&d).then_some((s.key, d))
    };
    layout.iter().map(value).collect::<Option<_>>().map(Data::Record).ok_or(StoreError::Unreadable)
}

/// `initial` with these states: a world of the program, whose laws hold of it.
pub fn world_of<P: Program>(app: &App<P>, initial: P::World, states: &Data) -> Result<P::World, StoreError> {
    (app.data_world)(initial, states).filter(lawful::<P>).ok_or(StoreError::Unreadable)
}

/// `initial` with the states of the store's bytes: exactly `version` and those the app stores, each of its type.
pub fn load<P: Program>(app: &App<P>, initial: P::World, bytes: &[u8]) -> Result<P::World, StoreError> {
    let document = json::parse(bytes).map_err(|_| StoreError::Unreadable)?;
    let (layout, members) = (layout(app.states), entries(&document)?);
    named(&layout, members, &["version"])?;
    world_of(app, initial, &values(&layout, members)?)
}

/// Writes these states of `data` as members of an object, each after a comma.
pub fn members(out: &mut String, layout: &[&'static State], data: &Data) -> Result<(), StoreError> {
    for s in layout {
        out.push(',');
        json::text(out, s.key);
        out.push(':');
        let d = data.field(s.key).ok_or(StoreError::Unwritable)?;
        json::encode(out, d, s.ty).map_err(|json::Full| StoreError::Full)?;
    }
    Ok(())
}

/// The bytes of a document with these members, each after a comma; one line.
pub fn document(members: &str) -> Result<Vec<u8>, StoreError> {
    let out = format!("{{\"version\":{FORMAT}{members}}}\n");
    if json::is_readable(&out) { Ok(out.into_bytes()) } else { Err(StoreError::Full) }
}

/// The canonical bytes of a world: the states that the app stores.
pub fn dump<P: Program>(app: &App<P>, world: &P::World) -> Result<Vec<u8>, StoreError> {
    let mut out = String::new();
    members(&mut out, &layout(app.states), &(app.world_data)(world))?;
    document(&out)
}

#[cfg(test)]
mod tests {
    use super::json::{decode, encode, member, parse};
    use super::{Store, StoreError, atomic, lock};
    use crate::rt::data::{Data, Shape, Ty};
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Duration;

    static INT: Ty = Ty { name: "Int", shape: Shape::Int, range: None, wanted: "", admits: |_| true };
    static TIME: Ty = Ty { name: "Time", shape: Shape::Time(|_| None), range: None, wanted: "", admits: |_| true };
    static TEXT: Ty = Ty { name: "Text", shape: Shape::Text, range: None, wanted: "", admits: |_| true };
    static ROW: Ty = Ty {
        name: "Row",
        shape: Shape::Record(&[("no", &INT), ("t", &TEXT)]),
        range: None,
        wanted: "",
        admits: |_| true,
    };
    static ROWS: Ty =
        Ty { name: "Map[Int, Row]", shape: Shape::Map(&INT, &ROW), range: None, wanted: "", admits: |_| true };
    static WORDS: Ty =
        Ty { name: "Map[Text, Int]", shape: Shape::Map(&TEXT, &INT), range: None, wanted: "", admits: |_| true };

    /// A directory of this test's own, removed when it ends.
    struct Dir(PathBuf);

    impl Dir {
        fn new(test: &str) -> Self {
            let path = std::env::temp_dir().join(format!("spec-lang-cli-store-{test}-{}", std::process::id()));
            assert!(fs::create_dir_all(&path).is_ok());
            Dir(path)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn read(text: &str, ty: &'static Ty) -> Option<Data> {
        let document = parse(format!("{{\"x\":{text}}}").as_bytes()).ok()?;
        decode(member(document.members()?, "x")?, ty)
    }

    #[test]
    fn a_text_is_read_back_whatever_is_in_it() {
        let all: String = (0..0x80_u8).map(char::from).chain(['\u{85}', 'é', '\u{2028}', '🦀']).collect();
        let mut written = String::new();
        super::json::text(&mut written, &all);
        assert!(written.contains("\\u000a") && !written.contains('\n'), "{written}");
        assert_eq!(read(&written, &TEXT), Some(Data::Text(all)));
    }

    #[test]
    fn a_failed_replace_keeps_the_old_bytes_and_no_temporary() {
        let dir = Dir::new("replace");
        // A directory in the store's place: the rename over it fails.
        let path = dir.0.join("store");
        assert!(fs::create_dir(&path).is_ok());
        assert!(atomic::replace(&path, b"new").is_err());
        let left: Vec<_> = fs::read_dir(&dir.0).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["store"]);
    }

    #[test]
    fn what_a_killed_process_left_is_removed() {
        let dir = Dir::new("sweep");
        let gone = Command::new("true").spawn().and_then(|mut child| child.wait().map(|_| child.id())).unwrap_or(0);
        let lives = std::process::id();
        let of = |pid: u32, own: &str| format!("{own}.{pid}.tmp");
        for name in [of(gone, "store"), of(lives, "store"), of(gone, "store.5"), of(gone, "other")] {
            assert!(fs::write(dir.0.join(name), "half").is_ok());
        }
        atomic::sweep(&dir.0.join("store"));
        let names = fs::read_dir(&dir.0).into_iter().flatten().flatten().map(|e| e.file_name());
        let mut left: Vec<_> = names.map(|name| name.to_string_lossy().into_owned()).collect();
        left.sort_unstable();
        // That of one that lives, and those of other stores.
        let mut stay = [of(gone, "other"), of(gone, "store.5"), of(lives, "store")];
        stay.sort_unstable();
        assert_eq!(left, stay);
    }

    #[test]
    fn a_missing_store_is_the_initial_world_and_an_unreadable_one_is_not() {
        let dir = Dir::new("missing");
        assert!(matches!(Store::at(dir.0.join("none")).bytes(), Ok(None)));
        assert!(matches!(Store::at(dir.0.clone()).bytes(), Err(StoreError::Unreadable)));
    }

    #[test]
    fn a_held_lock_is_contended_until_it_is_let_go() {
        let dir = Dir::new("lock");
        let path = dir.0.join("lock");
        let brief = Duration::from_millis(20);
        let held = lock::acquire(&path, lock::Mode::Exclusive, brief);
        assert!(held.is_ok());
        assert!(matches!(lock::acquire(&path, lock::Mode::Shared, brief), Err(lock::LockError::Contended)));
        drop(held);
        assert!(lock::acquire(&path, lock::Mode::Shared, brief).is_ok());
    }

    #[test]
    fn integers_are_exact_whole_and_within_2_53() {
        assert_eq!(read("9007199254740992", &INT), Some(Data::Int(9_007_199_254_740_992)));
        assert_eq!(read(" 0 ", &INT), Some(Data::Int(0)));
        for bad in ["9007199254740993", "1.0", "1e0", "01", "+1", "\"1\"", "true"] {
            assert_eq!(read(bad, &INT), None, "{bad}");
        }
        let mut out = String::new();
        assert!(encode(&mut out, &Data::Int((1 << 53) + 1), &INT).is_err());
    }

    #[test]
    fn a_time_is_its_nanoseconds_in_a_string() {
        let now = "1766448000000000001";
        assert_eq!(read(&format!("\"{now}\""), &TIME), Some(Data::Time(1_766_448_000_000_000_001)));
        assert_eq!(read("\"-5\"", &TIME), Some(Data::Time(-5)));
        for bad in [now, "\"\"", "\"01\"", "\"-0\"", "\"+1\"", "\" 1\"", "\"1s\""] {
            assert_eq!(read(bad, &TIME), None, "{bad}");
        }
        let mut out = String::new();
        assert!(encode(&mut out, &Data::Time(1_766_448_000_000_000_001), &TIME).is_ok());
        assert_eq!(out, format!("\"{now}\""));
    }

    #[test]
    fn strings_take_every_escape_and_no_lone_surrogate() {
        assert_eq!(read(r#""A😀\n\/é""#, &TEXT), Some(Data::Text("A😀\n/é".into())));
        for bad in [r#""\ud83d""#, r#""\ude00""#, r#""\x""#, "\"a\nb\"", r#""a"#, r#""a" 1"#] {
            assert_eq!(read(bad, &TEXT), None, "{bad}");
        }
    }

    #[test]
    fn an_object_has_exactly_its_keys_each_once() {
        assert!(read(r#"{"t":"a","no":1}"#, &ROW).is_some());
        for bad in [r#"{"no":1}"#, r#"{"no":1,"t":"a","u":1}"#, r#"{"no":1,"no":1,"t":"a"}"#, r#"{"no":1,"t":"a",}"#] {
            assert_eq!(read(bad, &ROW), None, "{bad}");
        }
    }

    #[test]
    fn a_map_is_its_values_when_they_hold_their_key() {
        let rows = r#"[{"no":1,"t":"a\"b"}]"#;
        let data = read(rows, &ROWS);
        assert!(matches!(&data, Some(Data::Map(m)) if m.len() == 1 && m[0].0 == Data::Int(1)));
        let mut out = String::new();
        assert!(data.is_some_and(|d| encode(&mut out, &d, &ROWS).is_ok()));
        assert_eq!(out, rows);
        assert_eq!(read(r#"[["a",1]]"#, &WORDS), Some(Data::Map(vec![(Data::Text("a".into()), Data::Int(1))])));
    }
}
