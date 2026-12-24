//! The `peer` library's runtime for Rust: a program that answers lines until its input ends. A line is a command of the
//! app and its arguments, with a tab between them. Each line the rule sent comes back after `> `, then `ok`, or
//! `no <why>` when it was refused; the store holds the new world before the first of them.

use crate::libs::cli::args::{Command, Invocation, commands, parse};
use crate::libs::cli::store::{Store, StoreError, dump, load, lock::PATIENCE};
use crate::rt::app::{App, NoteValue};
use crate::rt::data::Data;
use crate::rt::program::Program;
use crate::rt::settle;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// The process: its one argument, when there is one, is where the store is.
pub fn main<P: Program>(app: &'static App<P>) -> ExitCode {
    let commands = commands(app);
    let store = std::env::args_os().nth(1).map(PathBuf::from).or_else(|| noted(app)).map(Store::at);
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return ExitCode::FAILURE };
        let answer = match run(app, &commands, &line, store.as_ref()) {
            Ok(said) => said.lines().map(|l| format!("> {l}\n")).chain(["ok\n".into()]).collect(),
            Err(why) => format!("no {why}\n"),
        };
        if out.write_all(answer.as_bytes()).and_then(|()| out.flush()).is_err() {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// `@store(file(path))`.
fn noted<P: Program>(app: &App<P>) -> Option<PathBuf> {
    let NoteValue::Variant("file", args) = app.note("store")?.arg("at")? else { return None };
    match args.iter().find(|a| a.param == "path")?.value {
        NoteValue::Text(path) => Some(PathBuf::from(path)),
        _ => None,
    }
}

/// One line: the world from the store, the rule, the world back, and only then what the rule sent.
fn run<P: Program>(
    app: &App<P>,
    commands: &[Command<P>],
    line: &str,
    store: Option<&Store>,
) -> Result<String, String> {
    let words = line.split('\t').map(Into::into).collect();
    let (command, values) = match parse(words, commands) {
        Ok(Invocation::Run(command, values)) => (command, values),
        Ok(Invocation::Help | Invocation::NoArguments) => return Err("a line is a command".into()),
        Err(usage) => return Err(usage.to_string()),
    };
    let unkept = |e: StoreError| format!("store: {e}");
    let mut m = P::start().map_err(|h| h.message())?;
    let _lock = store.map(|s| s.lock(command.rule.writes, PATIENCE)).transpose().map_err(unkept)?;
    if let Some(bytes) = store.map(Store::bytes).transpose().map_err(unkept)?.flatten() {
        m.set_world(load(app, m.world().clone(), &bytes).map_err(unkept)?);
    }
    let values: Vec<Option<&Data>> = values.iter().map(Option::as_ref).collect();
    settle((command.rule.call)(&mut m, &values)).map_err(|h| h.message())?.map_err(|refused| refused.name.to_string())?;
    if let (Some(s), true) = (store, command.rule.writes) {
        s.replace(&dump(app, m.world()).map_err(unkept)?).map_err(unkept)?;
    }
    match app.read("out", "text").map(|r| (r.read)(&mut m)).transpose().map_err(|h| h.message())? {
        Some(Data::Text(said)) => Ok(said),
        _ => Ok(String::new()),
    }
}
