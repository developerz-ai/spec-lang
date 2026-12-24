//! The `cli` library's runtime for Rust, for an app in which something waits. A command does what is due, its rule and
//! what is ready, and ends; `serve` stays and does what falls due.

pub mod clock;
pub mod form;
pub mod sender;
pub mod signal;
pub mod turn;

use crate::libs::cli::args;
use crate::libs::cli::shell::{Failure, bin_of, emit, store_path, variable};
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::app::App as Manifest;
use crate::rt::data::Data;
use crate::rt::live::Waits;
use crate::rt::program::Program;
use clock::Clock;
use sender::{Sender, say};
use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Duration;
use turn::{App, Call, Left, Turns};

/// The command that stays.
const SERVE: &str = "serve";

/// The longest it sleeps before it looks at the clock and the file again.
const LONGEST_MS: u64 = 1000;

pub fn main<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>) -> ExitCode {
    let clock = variable(manifest, "CLOCK").map_or(Clock::System, |path| Clock::Pretended(path.into()));
    let app = App { manifest, waits, store: store_path(manifest).map(Store::at), clock };
    run(&app, std::env::args_os().skip(1).collect())
        .unwrap_or_else(|why| why.report(app.store.as_ref().map(Store::path)))
}

fn run<P: Program>(app: &App<P>, arguments: Vec<OsString>) -> Result<ExitCode, Failure> {
    let commands = args::commands(app.manifest);
    let falls = app.waits.falls;
    let help = args::help(bin_of(app.manifest), &commands, if falls { &[SERVE] } else { &[] });
    let stays = falls && arguments.first().is_some_and(|name| name == SERVE);
    let second = arguments.get(1).map(|a| a.to_string_lossy().into_owned());
    match args::parse(arguments, &commands) {
        Ok(args::Invocation::Help) => {
            emit(&mut std::io::stdout(), &help);
            Ok(ExitCode::SUCCESS)
        }
        Ok(args::Invocation::NoArguments) => {
            emit(&mut std::io::stderr(), &help);
            Ok(ExitCode::from(2))
        }
        _ if stays => match second {
            Some(argument) => Err(Failure::Usage(args::Usage::Unexpected(argument).to_string())),
            None => serve(app),
        },
        Ok(args::Invocation::Run(command, values)) => {
            call(app, Call { rule: command.rule, values, reply: None }).map(|()| ExitCode::SUCCESS)
        }
        Err(usage) => Err(Failure::Usage(usage.to_string())),
    }
}

/// Turns until the call has its answer and nothing is ready.
fn call<P: Program>(app: &App<P>, mut call: Call<P>) -> Result<(), Failure> {
    let mut turns = Turns::of(app);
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
        let left = sender.turn(Some(&mut call))?;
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
fn serve<P: Program>(app: &App<P>) -> Result<ExitCode, Failure> {
    let unheard = |e: std::io::Error| Failure::Stopped(format!("signals: {e}"));
    let mut sender = Sender::of(Turns::of(app), app.store.as_ref());
    // Listens first: whoever sees that it has its place may ask it to stop.
    let mut signals = signal::Signals::heard().map_err(unheard)?;
    sender.stay()?;
    let mut late = Late::default();
    while !signals.came() {
        let left = match sender.turn(None) {
            Err(Failure::Store(StoreError::Contended)) => continue,
            left => left?,
        };
        late.say(&left);
        let (more, next) = (left.more, left.next);
        sender.send(left.lines)?;
        while !more && !signals.came() && !sender.turns.is_changed() {
            let now = app.clock.now().map_err(Failure::Stopped)?;
            let wait = next.map_or(LONGEST_MS, |next| clock::ms_until(now, next).min(LONGEST_MS));
            if wait == 0 {
                break;
            }
            signals.sleep(Duration::from_millis(wait)).map_err(unheard)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Says on standard error that what was due did not fit into one turn, and when all of it was done.
#[derive(Debug, Default)]
struct Late {
    fell: usize,
    is_behind: bool,
}

impl Late {
    fn say(&mut self, left: &Left) {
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
