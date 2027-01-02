//! What a user of the shell sees, whatever the app does. Exit codes: 0 done, 1 refused, 2 usage, 3 store.

use super::store::StoreError;
use crate::rt::app::{App, NoteValue};
use crate::rt::program::Program;
use crate::rt::{Failure as Refusal, Halt, Why};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Why a run has no answer.
#[derive(Debug)]
pub enum Failure {
    Usage(String),
    /// The name of the error, and what the program has to say of it.
    Refused(String),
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
    /// `NotPaid: ticket 2 is not paid`.
    pub fn refused<P: Program>(app: &App<P>, refusal: &Refusal) -> Self {
        let said = (app.sentence)(refusal).map_or(String::new(), |said| format!(": {}", on_one_line(&said)));
        Failure::Refused(format!("{}{said}", refusal.name))
    }

    /// Says it on standard error; `path` is where the store is.
    pub fn report(&self, path: Option<&Path>) -> ExitCode {
        let (message, code) = match self {
            Failure::Usage(message) => (message.clone(), 2),
            Failure::Refused(message) => (message.clone(), 1),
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

/// A sign that begins another line, or moves or turns what is on the screen, stands there as in a literal.
fn on_one_line(sentence: &str) -> String {
    let mut out = String::with_capacity(sentence.len());
    for c in sentence.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || TURNS.contains(&c) => out.push_str(&format!("\\u{{{:X}}}", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}

/// What breaks a line or changes its direction and is no control character: U+061C, U+200E and what stands beside these.
const TURNS: [char; 14] = [
    '\u{61C}', '\u{200E}', '\u{200F}', '\u{2028}', '\u{2029}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
    '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

/// The whole text in one write. A stream that cannot take it (a closed pipe) has no one left to tell.
pub fn emit(stream: &mut dyn Write, text: &str) {
    let _ = stream.write_all(text.as_bytes()).and_then(|()| stream.flush());
}

/// `@store(file(path))`, or where `<BIN>_STORE` says; none for an app that keeps nothing.
pub fn store_path<P: Program>(app: &App<P>) -> Option<PathBuf> {
    let NoteValue::Variant("file", args) = app.note("store")?.arg("at")? else { return None };
    let NoteValue::Text(path) = args.iter().find(|a| a.param == "path")?.value else { return None };
    Some(variable(app, "STORE").map_or_else(|| PathBuf::from(path), PathBuf::from))
}

/// What `<BIN>_<NAME>` says, when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`.
pub fn variable<P: Program>(app: &App<P>, name: &str) -> Option<OsString> {
    std::env::var_os(format!("{}_{name}", app.variables)).filter(|v| !v.is_empty())
}
