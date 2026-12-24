//! A turn of an app in which something waits: one hold of the store's lock, some commits, one write. Killed before the
//! write, nothing of it happened.

use super::clock::Clock;
use super::form;
use crate::libs::cli::shell::Failure;
use crate::libs::cli::store::{Mark, Store};
use crate::rt::app::{App as Manifest, Rule};
use crate::rt::data::Data;
use crate::rt::live::{Did, Waits};
use crate::rt::program::Program;
use crate::rt::settle;
use crate::rt::time::Time;

/// How much one turn does: whoever waits for the lock has it soon.
const MOST: usize = 10_000;

/// How long the store may be behind when nothing but the time changed: that will be done again, the same.
const BEHIND: Time = Time(60_000_000_000);

/// What a turn needs of an app.
#[derive(Debug)]
pub struct App<P: Program> {
    pub manifest: &'static Manifest<P>,
    pub waits: &'static Waits<P>,
    /// Without one the world lives as long as the process.
    pub store: Option<Store>,
    pub clock: Clock,
}

/// A call that the user makes: what it came to when a turn got to it, and its lines, which are the answer to it.
#[derive(Debug)]
pub struct Call<P: 'static> {
    pub rule: &'static Rule<P>,
    pub values: Vec<Option<Data>>,
    pub reply: Option<Reply>,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub answer: Vec<String>,
    pub refused: Option<&'static str>,
}

/// What a turn leaves.
#[derive(Debug)]
pub struct Left {
    /// Something is ready or due that this turn had no room for.
    pub more: bool,
    /// When the next thing falls due.
    pub next: Option<Time>,
    /// The lines that nobody has sent yet, the first first.
    pub lines: Vec<String>,
    /// How many things fell due in it, and when the first of them was.
    pub fell: usize,
    pub since: Option<Time>,
}

/// The world of a turn, and what a store holds beside its states.
#[derive(Debug)]
pub struct Held<P> {
    pub m: P,
    /// What waits has said and nobody has sent yet.
    pub lines: Vec<String>,
    /// There was no store: the world begins.
    pub begins: bool,
}

#[derive(Debug)]
pub struct Turns<'a, P: Program> {
    app: &'a App<P>,
    /// The world of an app without a store.
    own: Option<Held<P>>,
    /// What the file was when the last turn let go of it.
    mark: Option<Mark>,
}

impl<'a, P: Program> Turns<'a, P> {
    pub fn of(app: &'a App<P>) -> Self {
        Turns { app, own: None, mark: None }
    }

    /// Does what is due, then `call`, then what is ready. `last` runs before the lock is let go, and is told what is left.
    pub fn take(&mut self, call: Option<&mut Call<P>>, last: impl FnOnce(&Left)) -> Result<Left, Failure> {
        self.hold(true, |app, held| app.perform(held, call), last)
    }

    /// Takes out so many lines, for they were sent, and does nothing else.
    pub fn sent(&mut self, count: usize, last: impl FnOnce(&Left)) -> Result<Left, Failure> {
        let taken = |app: &App<P>, held: &mut Held<P>| {
            let now = app.now(held)?;
            held.lines.drain(..count.min(held.lines.len()));
            app.left(held, now, 0, None)
        };
        self.hold(true, taken, last)
    }

    /// A call of a rule that only reads. Without a reply something is due, ready or not sent, which goes first.
    pub fn look(&mut self, call: &mut Call<P>) -> Result<(), Failure> {
        let looked = |app: &App<P>, held: &mut Held<P>| {
            let now = app.now(held)?;
            if !held.lines.is_empty() {
                return Ok(());
            }
            if let Some(live) = &app.waits.live {
                if (live.is_busy)(&mut held.m, now)? {
                    return Ok(());
                }
                (live.reach)(&mut held.m, now)?;
            }
            app.answer(held, call)
        };
        self.hold(false, looked, |()| {})
    }

    /// Whether another process wrote the store since the last turn.
    pub fn is_changed(&self) -> bool {
        self.app.store.as_ref().is_some_and(|s| s.mark() != self.mark)
    }

    /// Runs `body` on the world with the lock held from before the read until after the write, which only one that has
    /// it for itself makes.
    fn hold<T>(
        &mut self,
        writes: bool,
        body: impl FnOnce(&App<P>, &mut Held<P>) -> Result<T, Failure>,
        last: impl FnOnce(&T),
    ) -> Result<T, Failure> {
        let App { manifest, waits, store, .. } = self.app;
        let Some(store) = store else {
            let mut held = match self.own.take() {
                Some(held) => held,
                None => self.app.begin()?,
            };
            let value = body(self.app, &mut held)?;
            held.begins = false;
            self.own = Some(held);
            return Ok(value);
        };
        let _lock = store.lock(writes)?;
        let mut held = self.app.begin()?;
        let old = store.bytes()?;
        if let Some(bytes) = &old {
            form::load(manifest, waits, &mut held, bytes)?;
        }
        let at = self.app.time_of(&held);
        let before = if held.begins { None } else { form::beside(manifest, waits, &held) };
        let value = body(self.app, &mut held)?;
        let is_late = self.app.time_of(&held).0 - at.0 >= BEHIND.0;
        if writes && (is_late || before.is_none() || before != form::beside(manifest, waits, &held)) {
            let new = form::dump(manifest, waits, &held)?;
            if old.as_deref() != Some(new.as_slice()) {
                store.replace(&new)?;
            }
        }
        self.mark = store.mark();
        if writes {
            last(&value);
        }
        Ok(value)
    }
}

impl<P: Program> App<P> {
    fn begin(&self) -> Result<Held<P>, Failure> {
        let mut m = P::start()?;
        if let Some(live) = &self.waits.live {
            (live.open)(&mut m);
        }
        Ok(Held { m, lines: Vec::new(), begins: true })
    }

    fn time_of(&self, held: &Held<P>) -> Time {
        self.waits.live.as_ref().map_or(Time(0), |live| (live.now)(&held.m))
    }

    /// The time of a turn: the clock's, and never less than the world has seen.
    fn now(&self, held: &mut Held<P>) -> Result<Time, Failure> {
        let now = self.clock.now().map_err(Failure::Stopped)?;
        let Some(live) = &self.waits.live else { return Ok(now) };
        if held.begins {
            (live.start)(&mut held.m, now)?;
        }
        Ok(now.max((live.now)(&held.m)))
    }

    fn perform(&self, held: &mut Held<P>, call: Option<&mut Call<P>>) -> Result<Left, Failure> {
        let now = self.now(held)?;
        let live = self.waits.live.as_ref();
        let since = live.map(|live| (live.next)(&mut held.m)).transpose()?.flatten();
        let (mut room, mut fell) = (MOST, 0);
        self.go_on(held, now, &mut room, &mut fell)?;
        if room > 0 {
            if let Some(live) = live {
                (live.reach)(&mut held.m, now)?;
            }
            if let Some(call) = call.filter(|call| call.reply.is_none()) {
                self.answer(held, call)?;
                room -= 1;
                self.go_on(held, now, &mut room, &mut fell)?;
            }
        }
        self.left(held, now, fell, since)
    }

    /// Does what is ready and what is due while there is room. What is said is kept until somebody has sent it.
    fn go_on(&self, held: &mut Held<P>, now: Time, room: &mut usize, fell: &mut usize) -> Result<(), Failure> {
        let Some(live) = &self.waits.live else { return Ok(()) };
        while *room > 0 {
            let Some(did) = (live.advance)(&mut held.m, now)? else { break };
            *room -= 1;
            *fell += usize::from(did == Did::Fell);
            let said = self.said(held);
            held.lines.extend(said);
        }
        Ok(())
    }

    fn answer(&self, held: &mut Held<P>, call: &mut Call<P>) -> Result<(), Failure> {
        let values: Vec<Option<&Data>> = call.values.iter().map(Option::as_ref).collect();
        let reply = match &self.waits.live {
            Some(live) => (live.call)(&mut held.m, call.rule, &values),
            None => (call.rule.call)(&mut held.m, &values),
        };
        let refused = settle(reply)?.err().map(|refusal| refusal.name);
        call.reply = Some(Reply { answer: self.said(held), refused });
        Ok(())
    }

    /// The lines that were sent since the last look.
    fn said(&self, held: &mut Held<P>) -> Vec<String> {
        let out = self.waits.kept.iter().find(|k| k.library == "cli" && k.handler == "out" && k.name == "sent");
        match out.map(|out| (out.take)(&mut held.m)) {
            Some(Data::List(lines)) => super::texts(lines),
            _ => Vec::new(),
        }
    }

    fn left(&self, held: &mut Held<P>, now: Time, fell: usize, since: Option<Time>) -> Result<Left, Failure> {
        let (more, next) = match &self.waits.live {
            Some(live) => ((live.is_busy)(&mut held.m, now)?, (live.next)(&mut held.m)?),
            None => (false, None),
        };
        Ok(Left { more, next, lines: held.lines.clone(), fell, since })
    }
}
