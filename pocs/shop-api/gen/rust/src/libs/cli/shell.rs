//! What a user of the shell sees, whatever the app does. Exit codes: 0 done, 1 refused, 2 usage, 3 store.

use super::store::StoreError;
use crate::rt::app::{App, NoteValue};
use crate::rt::program::Program;
use crate::rt::{Halt, Why};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Why a run has no answer.
#[derive(Debug)]
pub enum Failure {
    Usage(String),
    Refused(&'static str),
    Store(StoreError),
    /// The log cannot be written.
    Log(String),
    /// It stopped: a checked type broken, an overflow, an output that nobody reads.
    Stopped(String),
}

impl From<Halt> for Failure {
    fn from(h: Halt) -> Self {
        match h.why() {
            Why::Stop { code, message } | Why::Blocked { code, message } => {
                Failure::Stopped(format!("{code}: {message}"))
            }
            Why::Fail(_) | Why::Check(_) => Failure::Stopped(h.message()),
        }
    }
}

impl From<StoreError> for Failure {
    fn from(e: StoreError) -> Self {
        Failure::Store(e)
    }
}

impl Failure {
    /// Says it on standard error; `path` is where the store is.
    pub fn report(&self, path: Option<&Path>) -> ExitCode {
        let (message, code) = match self {
            Failure::Usage(message) => (message.clone(), 2),
            Failure::Refused(name) => ((*name).to_string(), 1),
            Failure::Store(StoreError::Contended) => (StoreError::Contended.to_string(), 1),
            Failure::Store(why) => {
                let path = path.map_or(String::new(), |p| p.display().to_string());
                (format!("store {path}: {why}"), 3)
            }
            Failure::Log(message) => (message.clone(), 3),
            Failure::Stopped(message) => (message.clone(), 1),
        };
        emit(&mut std::io::stderr(), &format!("error: {message}\n"));
        ExitCode::from(code)
    }
}

/// The whole text in one write. A stream that cannot take it (a closed pipe) has no one left to tell.
pub fn emit(stream: &mut dyn Write, text: &str) {
    let _ = stream.write_all(text.as_bytes()).and_then(|()| stream.flush());
}

/// `@bin("todo")`, else the app's name.
pub fn bin_of<P: Program>(app: &App<P>) -> &'static str {
    app.note("bin").and_then(|n| n.text("name")).unwrap_or(app.name)
}

/// `@store(file(path))`, or where `<BIN>_STORE` says; none for an app that keeps nothing.
pub fn store_path<P: Program>(app: &App<P>) -> Option<PathBuf> {
    let NoteValue::Variant("file", args) = app.note("store")?.arg("at")? else { return None };
    let NoteValue::Text(path) = args.iter().find(|a| a.param == "path")?.value else { return None };
    Some(variable(app, "STORE").map_or_else(|| PathBuf::from(path), PathBuf::from))
}

/// What `<BIN>_<NAME>` says, when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`.
pub fn variable<P: Program>(app: &App<P>, name: &str) -> Option<OsString> {
    let bin = bin_of(app).to_uppercase().replace('-', "_");
    std::env::var_os(format!("{bin}_{name}")).filter(|v| !v.is_empty())
}
