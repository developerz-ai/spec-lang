//! The `cli` library's runtime for Rust, for an app in which something waits. A command does what is due, its rule and
//! what is ready, and ends when the calls to the outside that it makes are answered; `serve` stays and does what falls due.
//! Another library may bring commands of its own, and a `serve` in place of this one.

pub mod calls;
pub mod clock;
pub mod form;
pub mod sender;
pub mod signal;
pub mod threads;
pub mod turn;

use crate::libs::cli::args;
use crate::libs::cli::log::unlogged;
use crate::libs::cli::shell::{Failure, emit, store_path, variable};
use crate::libs::cli::store::lock::PATIENCE;
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::Failure as Refusal;
use crate::rt::app::App as Manifest;
use crate::rt::data::Data;
use crate::rt::live::{Came, Waits};
use crate::rt::program::Program;
use crate::rt::time::Time;
use calls::Ticket;
use clock::Clock;
use sender::{Sender, say};
use std::ffi::OsString;
use std::panic;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use turn::{App, Call, Command, Left, Turns};

/// The command that stays.
const SERVE: &str = "serve";
const USAGE: &str = "serve  stays, and does what falls due at its time; without it the next command does";

/// The longest it sleeps before it looks at the clock and the file again.
const LONGEST_MS: u64 = 1000;

/// The pause of whoever stays between two tries of a store that cannot be written: a disk may have room again.
pub const PAUSE: Duration = Duration::from_secs(1);

/// How long it waits for the calls that are out when it was told to end.
pub const LAST: Duration = Duration::from_secs(5);

/// A command that no rule of the program is.
#[derive(Debug)]
pub struct Own<P: Program> {
    pub name: &'static str,
    /// Its line in `--help`: with its arguments, and what it does.
    pub usage: &'static str,
    pub run: fn(&App<P>, &[String]) -> Result<ExitCode, Failure>,
}

pub fn main<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>) -> ExitCode {
    let own: &[Own<P>] = &[Own { name: SERVE, usage: USAGE, run: serve }];
    main_of(manifest, waits, if waits.falls { own } else { &[] })
}

/// A panic says its place alone, for its message could have a value in it: an address, a header, a body.
fn hide_messages() {
    panic::set_hook(Box::new(|panic| {
        let at = panic.location().map(|at| format!(" at {}:{}", at.file(), at.line())).unwrap_or_default();
        emit(&mut std::io::stderr(), &format!("error: E-RUNTIME: a panic{at}\n"));
    }));
}

pub fn main_of<P: Program>(manifest: &'static Manifest<P>, waits: &'static Waits<P>, own: &[Own<P>]) -> ExitCode {
    hide_messages();
    let clock = variable(manifest, "CLOCK").map_or(Clock::System, |path| Clock::Pretended(path.into()));
    let app = App { manifest, waits, store: store_path(manifest).map(Store::at), clock };
    run(&app, own, std::env::args_os().skip(1).collect())
        .unwrap_or_else(|why| why.report(app.store.as_ref().map(Store::path)))
}

fn run<P: Program>(app: &App<P>, own: &[Own<P>], arguments: Vec<OsString>) -> Result<ExitCode, Failure> {
    let commands = args::commands(app.manifest);
    let usages: Vec<&str> = own.iter().map(|o| o.usage).collect();
    let help = args::help(app.manifest.executable, &commands, &usages);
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
            (Some(other), _) => {
                emit(&mut std::io::stderr(), unlogged(app.manifest));
                (other.run)(app, &words)
            }
            (None, Ok(args::Invocation::Run(command, values))) => {
                emit(&mut std::io::stderr(), unlogged(app.manifest));
                call(app, Command { rule: command.rule, values, reply: None }).map(|()| ExitCode::SUCCESS)
            }
            (None, Err(usage)) => Err(Failure::Usage(usage.to_string())),
            (None, Ok(_)) => Ok(ExitCode::SUCCESS),
        },
    }
}

/// What a process waits for between two turns.
enum News {
    Reply(Ticket, Came),
    /// A signal.
    End,
}

/// The turns of a process, and where it hears of what happens between them.
struct Desk<'a, P: Program> {
    app: &'a App<P>,
    sender: Sender<'a, P>,
    news: Receiver<News>,
    tell: mpsc::Sender<News>,
    late: Late,
}

impl<'a, P: Program> Desk<'a, P> {
    fn of(app: &'a App<P>) -> Self {
        let (tell, news) = mpsc::channel();
        let replies = tell.clone();
        // Nobody hears it when the process ends, and then its call is made again.
        let told = move |ticket, came| drop(replies.send(News::Reply(ticket, came)));
        let turns = Turns::of(app, PATIENCE, Arc::new(told));
        Desk { app, sender: Sender::of(turns, app.store.as_ref()), news, tell, late: Late::default() }
    }

    fn turn(&mut self, calls: &mut [&mut dyn Call<P>]) -> Result<Left, Failure> {
        let left = self.sender.turn(calls)?;
        self.late.say(&left);
        Ok(left)
    }

    /// Waits until something is due, a reply comes, somebody ends it, or so long; and hears whatever has come by then.
    fn wait(&mut self, next: Option<Time>, most: Duration) -> Result<(), Failure> {
        let first = self.news.recv_timeout(self.app.wait(next)?.min(most)).ok();
        for news in first.into_iter().chain(self.news.try_iter()) {
            if let News::Reply(ticket, came) = news {
                self.sender.turns.calls.keep(ticket, came);
            }
        }
        Ok(())
    }

    /// Whether a turn has something to do: something is due, a reply is there, or a call that nobody makes any more.
    fn is_due(&self, next: Option<Time>) -> Result<bool, Failure> {
        Ok(self.app.wait(next)?.is_zero() || self.sender.turns.calls.is_ready(self.app.store.as_ref()))
    }
}

/// Turns until the call has its answer, nothing is ready and none of its calls to the outside is out.
fn call<P: Program>(app: &App<P>, mut call: Command<P>) -> Result<(), Failure> {
    let mut desk = Desk::of(app);
    if !call.rule.writes {
        desk.sender.turns.look(&mut call, false)?;
        if let Some(reply) = &call.reply {
            say(&reply.answer)?;
            return ended(app, reply.refused.as_ref());
        }
    }
    let mut answered = None;
    loop {
        let left = if call.reply.is_none() { desk.turn(&mut [&mut call])? } else { desk.turn(&mut [])? };
        if let (None, Some(reply)) = (&answered, &call.reply) {
            say(&reply.answer)?;
            answered = Some(reply.refused.clone());
        }
        desk.sender.turns.calls.go_out();
        desk.sender.send(left.lines)?;
        let more = left.more || answered.is_none();
        while !more && desk.sender.turns.calls.is_out() && !desk.is_due(left.next)? {
            desk.wait(left.next, Duration::MAX)?;
        }
        if !more && !desk.sender.turns.calls.is_out() {
            break;
        }
    }
    ended(app, answered.flatten().as_ref())
}

fn ended<P: Program>(app: &App<P>, refused: Option<&Refusal>) -> Result<(), Failure> {
    refused.map_or(Ok(()), |refusal| Err(Failure::refused(app.manifest, refusal)))
}

/// Turns whenever something is due, a reply came or another process wrote, until a signal ends it between two of them.
fn serve<P: Program>(app: &App<P>, arguments: &[String]) -> Result<ExitCode, Failure> {
    if let Some(argument) = arguments.first() {
        return Err(Failure::Usage(args::Usage::Unexpected(argument.clone()).to_string()));
    }
    let mut desk = Desk::of(app);
    // Listens first: whoever sees that it has its place may ask it to stop.
    let tell = desk.tell.clone();
    signal::hear(move || drop(tell.send(News::End))).map_err(|e| Failure::Stopped(format!("signals: {e}")))?;
    desk.sender.stay(signal::is_told)?;
    let mut end: Option<Instant> = None;
    loop {
        if end.is_none() && signal::is_told() {
            desk.sender.turns.calls.close();
            end = Some(Instant::now() + LAST);
        }
        if end.is_some_and(|end| !desk.sender.turns.calls.is_out() || Instant::now() >= end) {
            desk.sender.finish();
            return Ok(ExitCode::SUCCESS);
        }
        let left = match desk.turn(&mut []) {
            Err(Failure::Store(StoreError::Contended)) => continue,
            Err(Failure::Store(StoreError::Unwritable)) => {
                thread::sleep(PAUSE);
                continue;
            }
            left => left?,
        };
        desk.sender.turns.calls.go_out();
        if !desk.sender.send(left.lines)?.is_empty() {
            thread::sleep(PAUSE);
            continue;
        }
        let is_told = |end: Option<Instant>| end.map_or(signal::is_told(), |end| Instant::now() >= end);
        while !left.more && !is_told(end) && !desk.sender.turns.is_changed() && !desk.is_due(left.next)? {
            let most = end.map_or(Duration::MAX, |end| end.saturating_duration_since(Instant::now()));
            desk.wait(left.next, most)?;
        }
    }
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

#[cfg(test)]
mod tests {
    use std::env;
    use std::process::Command;

    /// Asked by the one below, in a process of its own: whoever tells of a panic is one for the whole process.
    #[test]
    #[ignore = "it panics"]
    fn panics() {
        super::hide_messages();
        assert_eq!("SECRET-1-", "", "SECRET-2-");
    }

    #[test]
    fn a_panic_says_its_place_alone() {
        let name = module_path!().split_once("::").map_or("", |(_, inside)| inside);
        let mut again = Command::new(env::current_exe().expect("this test"));
        let ran =
            again.args(["--ignored", "--exact", "--nocapture", &format!("{name}::panics")]).output().expect("ran");
        let said = [ran.stdout, ran.stderr].concat();
        let said = String::from_utf8_lossy(&said);
        assert!(said.contains("error: E-RUNTIME: a panic at "), "{said}");
        assert!(!said.contains("SECRET-"), "{said}");
    }
}
