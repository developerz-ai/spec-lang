//! The `cli` library's runtime for Rust, for an app in which something waits. A command does what is due, its rule and
//! what is ready, and ends; `serve` stays and does what falls due. Another library may bring commands of its own, and a
//! `serve` in place of this one.

pub mod clock;
pub mod form;
pub mod sender;
pub mod signal;
pub mod turn;

use crate::libs::cli::args;
use crate::libs::cli::shell::{Failure, bin_of, emit, store_path, variable};
use crate::libs::cli::store::lock::PATIENCE;
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::app::App as Manifest;
use crate::rt::data::Data;
use crate::rt::live::Waits;
use crate::rt::program::Program;
use crate::rt::time::Time;
use clock::Clock;
use sender::{Sender, say};
use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Duration;
use turn::{App, Command, Left, Turns};

/// The command that stays.
const SERVE: &str = "serve";

/// The longest it sleeps before it looks at the clock and the file again.
const LONGEST_MS: u64 = 1000;

/// A command that no rule of the program is.
#[derive(Debug)]
pub struct Own<P: Program> {
    pub name: &'static str,
    /// With its arguments, for `--help`.
    pub usage: &'static str,
    pub run: fn(&App<P>, &[String]) -> Result<ExitCode, Failure>,
}

pub fn main<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>) -> ExitCode {
    let own: &[Own<P>] = &[Own { name: SERVE, usage: SERVE, run: serve }];
    main_of(manifest, waits, if waits.falls { own } else { &[] })
}

pub fn main_of<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>, own: &[Own<P>]) -> ExitCode {
    let clock = variable(manifest, "CLOCK").map_or(Clock::System, |path| Clock::Pretended(path.into()));
    let app = App { manifest, waits, store: store_path(manifest).map(Store::at), clock };
    run(&app, own, std::env::args_os().skip(1).collect())
        .unwrap_or_else(|why| why.report(app.store.as_ref().map(Store::path)))
}

fn run<P: Program>(app: &App<P>, own: &[Own<P>], arguments: Vec<OsString>) -> Result<ExitCode, Failure> {
    let commands = args::commands(app.manifest);
    let usages: Vec<&str> = own.iter().map(|o| o.usage).collect();
    let help = args::help(bin_of(app.manifest), &commands, &usages);
    let other = own.iter().find(|o| arguments.first().is_some_and(|name| name == o.name));
    let words: Vec<String> = arguments.iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    match args::parse(arguments, &commands) {
        Ok(args::Invocation::Help) => {
            emit(&mut std::io::stdout(), &help);
            Ok(ExitCode::SUCCESS)
        }
        Ok(args::Invocation::NoArguments) => {
            emit(&mut std::io::stderr(), &help);
            Ok(ExitCode::from(2))
        }
        parsed => match (other, parsed) {
            (Some(other), _) => (other.run)(app, &words),
            (None, Ok(args::Invocation::Run(command, values))) => {
                call(app, Command { rule: command.rule, values, reply: None }).map(|()| ExitCode::SUCCESS)
            }
            (None, Err(usage)) => Err(Failure::Usage(usage.to_string())),
            (None, Ok(_)) => Ok(ExitCode::SUCCESS),
        },
    }
}

/// Turns until the call has its answer and nothing is ready.
fn call<P: Program>(app: &App<P>, mut call: Command<P>) -> Result<(), Failure> {
    let mut turns = Turns::of(app, PATIENCE);
    if !call.rule.writes {
        turns.look(&mut call)?;
        if let Some(reply) = &call.reply {
            say(&reply.answer)?;
            return reply.refused.map_or(Ok(()), |name| Err(Failure::Refused(name)));
        }
    }
    let mut sender = Sender::of(turns, app.store.as_ref());
    let mut late = Late::default();
    let mut answered = None;
    loop {
        let left = if call.reply.is_none() { sender.turn(&mut [&mut call])? } else { sender.turn(&mut [])? };
        late.say(&left);
        if let (None, Some(reply)) = (&answered, &call.reply) {
            say(&reply.answer)?;
            answered = Some(reply.refused);
        }
        let more = left.more;
        sender.send(left.lines)?;
        if !more && answered.is_some() {
            break;
        }
    }
    answered.flatten().map_or(Ok(()), |name| Err(Failure::Refused(name)))
}

/// Turns whenever something is due or another process wrote, until a signal ends it between two of them.
fn serve<P: Program>(app: &App<P>, arguments: &[String]) -> Result<ExitCode, Failure> {
    if let Some(argument) = arguments.first() {
        return Err(Failure::Usage(args::Usage::Unexpected(argument.clone()).to_string()));
    }
    let unheard = |e: std::io::Error| Failure::Stopped(format!("signals: {e}"));
    let mut sender = Sender::of(Turns::of(app, PATIENCE), app.store.as_ref());
    sender.stay()?;
    let mut signals = signal::Signals::heard().map_err(unheard)?;
    let mut late = Late::default();
    while !signals.came() {
        let left = match sender.turn(&mut []) {
            Err(Failure::Store(StoreError::Contended)) => continue,
            left => left?,
        };
        late.say(&left);
        let (more, next) = (left.more, left.next);
        sender.send(left.lines)?;
        while !more && !signals.came() && !sender.turns.is_changed() {
            let wait = app.wait(next)?;
            if wait.is_zero() {
                break;
            }
            signals.sleep(wait).map_err(unheard)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

impl<P: Program> App<P> {
    /// How long until the next thing is due, one second at most: then the clock and the file are looked at.
    pub fn wait(&self, next: Option<Time>) -> Result<Duration, Failure> {
        let now = self.clock.now().map_err(Failure::Stopped)?;
        Ok(Duration::from_millis(next.map_or(LONGEST_MS, |next| clock::ms_until(now, next).min(LONGEST_MS))))
    }
}

/// Says on standard error that what was due did not fit into one turn, and when all of it was done.
#[derive(Debug, Default)]
pub struct Late {
    fell: usize,
    is_behind: bool,
}

impl Late {
    pub fn say(&mut self, left: &Left) {
        self.fell += left.fell;
        let since = left.since.filter(|_| left.more && !self.is_behind && left.fell > 0);
        if let Some(since) = since {
            self.is_behind = true;
            emit(&mut std::io::stderr(), &format!("catching up: due since {}\n", clock::moment(since)));
        }
        if left.more {
            return;
        }
        if self.is_behind {
            emit(&mut std::io::stderr(), &format!("caught up: {} done\n", self.fell));
        }
        *self = Late::default();
    }
}

/// The texts of a list of them.
fn texts(list: Vec<Data>) -> Vec<String> {
    list.into_iter().filter_map(|d| if let Data::Text(t) = d { Some(t) } else { None }).collect()
}
