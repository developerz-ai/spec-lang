//! The `cli` library's runtime for Rust: a program its user runs from a shell. Reads the app's manifest
//! (`crate::rt::app::App`): `@bin`, `@store`, every rule with `@on(cli(..))`, and `out.text` for what a command
//! printed. An app in which something waits has `waits/` beside it, whose `main` runs it instead.

pub mod args;
pub mod log;
pub mod shell;
pub mod store;

use crate::rt::app::{App, Rule};
use crate::rt::data::Data;
use crate::rt::program::Program;
use crate::rt::settle;
use log::{CallLog, Ended};
use shell::{Failure, emit};
use std::process::ExitCode;

pub fn main<P: Program>(app: &'static App<P>) -> ExitCode {
    let commands = args::commands(app);
    let help = args::help(shell::bin_of(app), &commands, &[]);
    let (command, values) = match args::parse(std::env::args_os().skip(1).collect(), &commands) {
        Ok(args::Invocation::Run(c, v)) => (c, v),
        Ok(args::Invocation::Help) => {
            emit(&mut std::io::stdout(), &help);
            return ExitCode::SUCCESS;
        }
        Ok(args::Invocation::NoArguments) => {
            emit(&mut std::io::stderr(), &help);
            return ExitCode::from(2);
        }
        Err(usage) => return Failure::Usage(usage.to_string()).report(None),
    };
    let store = shell::store_path(app).map(store::Store::at);
    if store.is_none() {
        emit(&mut std::io::stderr(), log::unlogged(app));
    }
    match run(app, command.rule, &values, store.as_ref()) {
        Ok(text) => {
            emit(&mut std::io::stdout(), &text);
            ExitCode::SUCCESS
        }
        Err(why) => why.report(store.as_ref().map(store::Store::path)),
    }
}

/// One command: the world from the store, the rule, the world back when it wrote and changed, and the text it
/// printed (`out.text`), sent only after the store holds the new world.
fn run<P: Program>(
    app: &App<P>,
    rule: &Rule<P>,
    values: &[Option<Data>],
    store: Option<&store::Store>,
) -> Result<String, Failure> {
    let mut m = P::start()?;
    let log = if store.is_some() { CallLog::of(app)? } else { None };
    let lock = store.map(|s| s.lock(rule.writes, store::lock::PATIENCE)).transpose()?;
    let before = store.map(store::Store::bytes).transpose()?.flatten();
    if let Some(bytes) = &before {
        let world = store::load(app, m.world().clone(), bytes)?;
        m.set_world(world);
    }
    let given: Vec<Option<&Data>> = values.iter().map(Option::as_ref).collect();
    let reply = settle((rule.call)(&mut m, &given))?.map_err(|refusal| refusal.name);
    let mut wrote = None;
    if let (Some(s), true, Ok(_)) = (store, rule.writes, &reply) {
        let after = store::dump(app, m.world())?;
        if before.as_deref() != Some(after.as_slice()) {
            s.replace(&after)?;
            wrote = Some(after);
        }
    }
    if let Some(log) = log {
        let reply = reply.as_ref().map_err(|name| *name);
        let call = Ended { rule, args: values, reply, read: before.as_deref(), wrote: wrote.as_deref() };
        if let Err(why) = log.add(app, &call) {
            // The call was made and the store has it: what is wrong is the log alone.
            emit(&mut std::io::stderr(), &format!("{why}\n"));
        }
    }
    drop(lock);
    reply.map_err(Failure::Refused)?;
    let text = match app.read("out", "text") {
        Some(r) => match (r.read)(&mut m)? {
            Data::Text(t) => t,
            _ => String::new(),
        },
        None => String::new(),
    };
    Ok(text)
}
