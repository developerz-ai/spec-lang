//! Between the requests and the world, which one thread has. A question is answered at once, a call waits for the next
//! turn, and every call of a turn has its answer after the one write.

use super::answer::{Answer, Told, given, refused, stopped, unstored, wrong};
use super::request::{Sent, arguments};
use super::routes::{Called, KeyIn, Routes};
use crate::libs::cli::shell::Failure;
use crate::libs::cli::store::{StoreError, json};
use crate::libs::cli_waits;
use crate::libs::cli_waits::sender::Sender;
use crate::libs::cli_waits::turn::{Call, Left, reply};
use crate::rt::data::{Data, Shape};
use crate::rt::live::Live;
use crate::rt::program::Program;
use crate::rt::{Halt, settle};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// How long a call waits for a store that another process has.
const PATIENCE: Duration = Duration::from_secs(10);
/// So many calls are written at once.
pub const TOGETHER: usize = 256;
/// The pause between two tries of a lock.
const PAUSE: Duration = Duration::from_millis(20);

/// What a request came to, and what the log says of it.
#[derive(Debug)]
pub struct Done {
    pub answer: Answer,
    /// Who asked, as JSON, when that is an id.
    pub by: Option<String>,
    /// The code of a stop.
    pub stop: Option<&'static str>,
}

/// A request that has become a call; who asks is looked up in the world that the call meets.
#[derive(Debug)]
pub struct Request {
    /// Its number among the routes.
    pub route: usize,
    /// Which caller's key it has, and that key.
    pub key: Option<(usize, String)>,
    pub sent: Sent,
    pub to: mpsc::SyncSender<Done>,
}

/// One that waits for its turn.
struct Waiting<'a, P: 'static> {
    request: Request,
    routes: &'a Routes<P>,
    told: Told,
    done: Option<Done>,
    since: Instant,
}

impl<P: Program> Waiting<'_, P> {
    /// Nobody waits for it when the connection has ended.
    fn settle(self, answer: Option<Answer>) {
        let said = answer.map(|answer| Done { answer, by: None, stop: None });
        if let Some(done) = said.or(self.done) {
            let _ = self.request.to.send(done);
        }
    }

    fn made(&self, m: &mut P, live: Option<&Live<P>>, by: &mut Option<String>) -> Result<Answer, Halt> {
        let route = &self.routes.all[self.request.route];
        // Who asks comes first: nobody else is told what is wrong with their request.
        let caller = match &route.by {
            Some(asked) => match self.caller(m, matches!(asked.param.ty.shape, Shape::Option(_)))? {
                Ok(caller) => Some((asked, caller)),
                Err(answer) => return Ok(answer),
            },
            None => None,
        };
        if let Some((asked, caller)) = &caller {
            // An id says nothing of whoever has it, where no label says otherwise; any other value may be one that nobody
            // writes down.
            let is_id = asked.param.ty.wanted.trim_start_matches("Option[").starts_with("Id[");
            if is_id && !route.hides_caller && *caller != Data::None {
                let mut out = String::new();
                json::encode_whole(&mut out, caller, asked.param.ty);
                *by = Some(out);
            }
        }
        let size = route.params.len() + usize::from(route.by.is_some());
        let mut values = match arguments(&route.params, size, &self.request.sent) {
            Ok(values) => values,
            Err(answer) => return Ok(answer),
        };
        if let Some((asked, caller)) = caller {
            values[asked.at] = Some(caller);
        }
        let values: Vec<Option<&Data>> = values.iter().map(Option::as_ref).collect();
        let replied = match &route.called {
            Called::Rule(rule) => reply(rule, &values, m, live)?,
            Called::Fn(f) => settle((f.call)(m, &values))?,
        };
        Ok(match replied {
            Ok(value) => given(&value, route.called.result()),
            Err(failure) => refused(&failure, self.told),
        })
    }

    /// The value of `by`, or the answer that nobody knows who asks.
    fn caller(&self, m: &mut P, may_lack: bool) -> Result<Result<Data, Answer>, Halt> {
        let Some((i, key)) = &self.request.key else {
            return Ok(if may_lack { Ok(Data::None) } else { Err(self.unknown()) });
        };
        let caller = &self.routes.callers[*i];
        let whose = settle((caller.who.call)(m, &[Some(&Data::Text(key.clone()))]))?;
        Ok(match whose {
            Ok(Data::Some(who)) => Ok(if may_lack { Data::Some(who) } else { *who }),
            _ => Err(self.unknown()),
        })
    }

    fn unknown(&self) -> Answer {
        let name = |key| match key {
            KeyIn::Bearer => "Bearer",
            KeyIn::Cookie(_) => "Key in=\"cookie\"",
            KeyIn::Header(_) => "Key in=\"header\"",
        };
        let names: Vec<&str> = self.routes.callers.iter().map(|c| name(c.key)).collect();
        let mut answer = wrong(401, "Unauthorized", &[]);
        answer.headers.push(("WWW-Authenticate", names.join(", ")));
        answer
    }
}

impl<P: Program> Call<P> for Waiting<'_, P> {
    fn reads(&self) -> bool {
        match &self.routes.all[self.request.route].called {
            Called::Rule(rule) => !rule.writes,
            Called::Fn(_) => true,
        }
    }

    fn make(&mut self, m: &mut P, live: Option<&Live<P>>) -> Result<(), Halt> {
        let mut by = None;
        let made = self.made(m, live, &mut by);
        self.done = Some(match &made {
            Ok(answer) => Done { answer: answer.clone(), by, stop: None },
            // `stopped` says it, when the world is as before.
            Err(_) => Done { answer: stopped(), by, stop: None },
        });
        made.map(|_| ())
    }

    fn stopped(&mut self, code: &'static str) -> bool {
        let by = self.done.take().and_then(|done| done.by);
        self.done = Some(Done { answer: stopped(), by, stop: Some(code) });
        true
    }
}

/// The calls that wait, and whoever makes the turns.
pub struct Desk<'a, P: Program> {
    pub sender: Sender<'a, P>,
    routes: &'a Routes<P>,
    told: Told,
    waiting: Vec<Waiting<'a, P>>,
}

/// After a turn that did nothing.
const NOTHING: Left = Left { more: true, next: None, lines: Vec::new(), fell: 0, since: None };

impl<'a, P: Program> Desk<'a, P> {
    pub fn of(sender: Sender<'a, P>, routes: &'a Routes<P>, told: Told) -> Self {
        Desk { sender, routes, told, waiting: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn has_room(&self) -> bool {
        self.waiting.len() < TOGETHER
    }

    /// Answers a question at once. When something is due first, or another process has the store, it waits like any other.
    pub fn ask(&mut self, request: Request) {
        let (routes, told) = (self.routes, self.told);
        let mut one = Waiting { request, routes, told, done: None, since: Instant::now() };
        if one.reads() && self.sender.turns.look(&mut one, true).is_ok_and(|looked| looked) {
            one.settle(None);
        } else {
            one.done = None;
            self.waiting.push(one);
        }
    }

    /// The first turn, before anybody asks: for it the server waits however long another process has the store. `None`: it
    /// was told to end meanwhile.
    pub fn first(&mut self, is_told: impl Fn() -> bool) -> Result<Option<Left>, Failure> {
        while !is_told() {
            match self.sender.turn(&mut []) {
                Err(Failure::Store(StoreError::Contended)) => thread::sleep(PAUSE),
                // It is tried again when it listens: whoever asks for no write has an answer.
                Err(Failure::Store(StoreError::Unwritable)) => return Ok(Some(NOTHING)),
                left => return left.map(Some),
            }
        }
        Ok(None)
    }

    /// One turn with the calls that wait; the error is one that the server cannot live with.
    pub fn turn(&mut self) -> Result<Left, Failure> {
        let mut entries = std::mem::take(&mut self.waiting);
        match self.with(&mut entries) {
            Ok(left) => {
                self.answered(entries);
                Ok(left)
            }
            Err(Failure::Store(StoreError::Contended)) => {
                // Nothing was done. Whoever has waited too long is told.
                let (late, soon) = entries.into_iter().partition(|e| e.since.elapsed() > PATIENCE);
                self.waiting = soon;
                tell(late, &StoreError::Contended);
                thread::sleep(PAUSE);
                Ok(NOTHING)
            }
            // One of them does not fit into the store, and the others do.
            Err(Failure::Store(StoreError::Full)) if entries.len() > 1 => self.one_by_one(entries),
            Err(Failure::Store(StoreError::Unwritable)) => {
                if entries.is_empty() {
                    thread::sleep(cli_waits::PAUSE);
                }
                tell(entries, &StoreError::Unwritable);
                Ok(NOTHING)
            }
            Err(Failure::Store(StoreError::Full)) if !entries.is_empty() => {
                tell(entries, &StoreError::Full);
                Ok(NOTHING)
            }
            Err(why) => {
                tell(entries, &StoreError::Contended);
                Err(why)
            }
        }
    }

    fn with(&mut self, entries: &mut [Waiting<'a, P>]) -> Result<Left, Failure> {
        // What they came to in a turn that was not written.
        entries.iter_mut().for_each(|e| e.done = None);
        let mut calls: Vec<&mut dyn Call<P>> = entries.iter_mut().map(|e| e as &mut dyn Call<P>).collect();
        self.sender.turn(&mut calls)
    }

    /// A turn may have had no room for some: they are the first of the next.
    fn answered(&mut self, entries: Vec<Waiting<'a, P>>) {
        for e in entries {
            if e.done.is_some() {
                e.settle(None);
            } else {
                self.waiting.push(e);
            }
        }
    }

    fn one_by_one(&mut self, entries: Vec<Waiting<'a, P>>) -> Result<Left, Failure> {
        for e in entries {
            let mut one = [e];
            let left = self.with(&mut one);
            match left {
                Ok(_) => self.answered(one.into()),
                Err(Failure::Store(StoreError::Contended)) => self.waiting.extend(one),
                Err(Failure::Store(why)) => tell(one, &why),
                Err(why) => {
                    tell(one, &StoreError::Contended);
                    return Err(why);
                }
            }
        }
        Ok(NOTHING)
    }
}

fn tell<'a, P: Program>(entries: impl IntoIterator<Item = Waiting<'a, P>>, why: &StoreError) {
    entries.into_iter().for_each(|e| e.settle(Some(unstored(why))));
}

#[cfg(test)]
mod tests {
    use crate::libs::cli_waits::clock::Clock;
    use crate::libs::cli_waits::turn::{App, Call, Turns};
    use crate::machine::Machine;
    use crate::manifest::{APP, WAITS};
    use crate::rt::Halt;
    use crate::rt::live::Live;
    use std::sync::Arc;
    use std::time::Duration;

    /// Somebody who has others beside them.
    #[derive(Default)]
    struct Asked {
        panics: bool,
        is_made: bool,
        code: Option<&'static str>,
    }

    impl Call<Machine> for Asked {
        fn reads(&self) -> bool {
            false
        }

        /// Before it panics it says a line.
        fn make(&mut self, m: &mut Machine, _: Option<&Live<Machine>>) -> Result<(), Halt> {
            if self.panics {
                m.push_out_sent("lost".into());
                panic!("a test");
            }
            self.is_made = true;
            Ok(())
        }

        fn stopped(&mut self, code: &'static str) -> bool {
            self.code = Some(code);
            true
        }
    }

    #[test]
    fn a_panic_costs_the_request_that_it_came_of() {
        let app = App { manifest: &APP, waits: &WAITS, store: None, clock: Clock::System };
        let mut turns = Turns::of(&app, Duration::ZERO, Arc::new(|_, _| ()));
        let (mut panics, mut other) = (Asked { panics: true, ..Asked::default() }, Asked::default());
        let left = turns.take(&mut [&mut panics, &mut other], 0, |_| ()).unwrap();
        assert!(left.lines.is_empty(), "what it said is undone");
        assert_eq!((panics.code, panics.is_made), (Some("E-RUNTIME"), false));
        assert_eq!((other.code, other.is_made), (None, true));
    }
}
