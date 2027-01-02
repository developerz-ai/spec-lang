//! The calls of an app, written down for `spec-lang retrace`. `libs/cli/README.md` says what a line holds, for every
//! language.

use super::shell::{Failure, variable};
use super::store::{self, json};
use crate::rt::app::{App, Rule};
use crate::rt::data::{Data, Ty};
use crate::rt::program::Program;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// A call that ended: an argument for each parameter, `None` where it was left out.
pub struct Ended<'a, P> {
    pub rule: &'a Rule<P>,
    pub args: &'a [Option<Data>],
    /// What the rule gave, or the name of its failure.
    pub reply: Result<&'a Data, &'static str>,
    /// The store it read, and the one that took its place.
    pub read: Option<&'a [u8]>,
    pub wrote: Option<&'a [u8]>,
}

/// Where `<BIN>_LOG` says that the calls go.
#[derive(Debug)]
pub struct CallLog {
    path: PathBuf,
    file: File,
}

impl CallLog {
    /// `None` where nobody asks for one.
    pub fn of<P: Program>(app: &App<P>) -> Result<Option<Self>, Failure> {
        let Some(path) = variable(app, "LOG").map(PathBuf::from) else { return Ok(None) };
        match OpenOptions::new().append(true).create(true).mode(0o600).open(&path) {
            Ok(file) => Ok(Some(CallLog { path, file })),
            Err(_) => Err(Failure::Log(unwritable(&path))),
        }
    }

    /// Whoever calls it holds the store's lock. Gives what went wrong.
    pub fn add<P: Program>(&self, app: &App<P>, call: &Ended<'_, P>) -> Result<(), String> {
        let write = || -> io::Result<()> {
            let first = self.file.metadata()?.len() == 0;
            let begins = if first { begins(app, call.read) } else { String::new() };
            (&self.file).write_all((begins + &lines_of(app, call)).as_bytes())
        };
        write().map_err(|_| unwritable(&self.path))
    }
}

fn unwritable(path: &Path) -> String {
    format!("log {}: unwritable", path.display())
}

/// What an app says that writes none, when one is asked for.
pub fn unlogged<P: Program>(app: &App<P>) -> &'static str {
    match variable(app, "LOG") {
        Some(_) => {
            "no log: an app with a store writes one, but no server, and none that waits, reads the clock or draws\n"
        }
        None => "",
    }
}

/// The line before the first call: the store that it read, or the world that a missing one is. A world that does not fit
/// into a store is never written, so no call reads another.
fn begins<P: Program>(app: &App<P>, read: Option<&[u8]>) -> String {
    let initial = || store::dump(app, P::start().ok()?.world()).ok();
    match read {
        Some(_) => world_line(app, read),
        None => world_line(app, initial().as_deref()),
    }
}

/// The lines of a call.
fn lines_of<P: Program>(app: &App<P>, call: &Ended<'_, P>) -> String {
    let labelled = app.hidden.of(call.rule.qualified);
    let mut hidden: Vec<&'static str> = Vec::new();
    let mut shown = |name: &'static str, ty: &'static Ty, value: Option<&Data>| {
        let mut out = String::new();
        let written = !labelled.contains(&name) && value.is_some_and(|v| json::encode(&mut out, v, ty).is_ok());
        if !written {
            hidden.push(name);
        }
        written.then_some(out)
    };
    let mut args = Vec::new();
    for (p, value) in call.rule.params.iter().zip(call.args) {
        if value.is_none() && !labelled.contains(&p.name) {
            continue;
        }
        if let Some(value) = shown(p.name, p.ty, value.as_ref()) {
            args.push(format!("{}:{value}", quoted(p.name)));
        }
    }
    let gave = match call.reply {
        Ok(value) => shown("reply", call.rule.result, Some(value)).map(|value| format!(",\"ok\":{value}")),
        Err(name) => Some(format!(",\"fails\":{}", quoted(name))),
    };
    // Whoever makes the calls again cannot make one with an argument that is not shown, and goes on from what it left.
    let unknown = call.rule.params.iter().any(|p| hidden.contains(&p.name));
    let mut out = String::new();
    let _ = write!(out, "{{\"rule\":{},\"args\":{{{}}}", quoted(call.rule.qualified), args.join(","));
    out.push_str(&gave.unwrap_or_default());
    // Whoever knows the program could try short values of a state until the hash is right.
    if !app.hidden.world || call.read.is_none() {
        let _ = write!(out, ",\"from\":\"{:016x}\"", hash(call.read.unwrap_or_default()));
    }
    if !hidden.is_empty() {
        let names: Vec<String> = hidden.iter().map(|name| quoted(name)).collect();
        let _ = write!(out, ",\"hidden\":[{}]", names.join(","));
    }
    out.push_str("}\n");
    if unknown {
        out.push_str(&world_line(app, call.wrote));
    }
    out
}

/// A store as a line. No text of JSON has a line feed in it as it is, so all of them are white space.
fn world_line<P: Program>(app: &App<P>, store: Option<&[u8]>) -> String {
    let Some(bytes) = store else { return String::new() };
    let shown = if app.hidden.world { "null".into() } else { String::from_utf8_lossy(bytes).replace(['\r', '\n'], "") };
    format!("{{\"world\":{shown}}}\n")
}

fn quoted(text: &str) -> String {
    let mut out = String::new();
    json::text(&mut out, text);
    out
}

/// FNV-1a, 64 bits.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}
