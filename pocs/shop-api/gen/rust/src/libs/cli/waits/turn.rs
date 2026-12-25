//! A turn of an app in which something waits: one hold of the store's lock, some commits, one write. Killed before the
//! write, nothing of it happened. The calls to the outside that it came to go out when it has let go.

use super::calls::{Calls, Told};
use super::clock::Clock;
use super::form;
use crate::libs::cli::shell::Failure;
use crate::libs::cli::store::{Mark, Store};
use crate::rt::app::{App as Manifest, Rule};
use crate::rt::data::Data;
use crate::rt::live::{Did, Live, Waits};
use crate::rt::program::Program;
use crate::rt::time::Time;
use crate::rt::{Failure as Refusal, Halt, Why, settle, undo};
use std::time::Duration;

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

/// What somebody outside asks of the world, and has the answer of when the turn is written.
pub trait Call<P: Program> {
    /// It changes nothing.
    fn reads(&self) -> bool;
    /// Makes it, in the world of a turn; a refusal undoes itself. Once more in the next turn, if this one is not written.
    fn make(&mut self, m: &mut P, live: Option<&Live<P>>) -> Result<(), Halt>;
    /// Takes the lines of its own rule, or gives them back to be sent like those of what waits.
    fn said(&mut self, lines: Vec<String>) -> Vec<String> {
        lines
    }
    /// The program stopped with this code, in it or in what it made ready, and the world is as before it. One that does
    /// not take that ends the app.
    fn stopped(&mut self, _code: &'static str) -> bool {
        false
    }
}

/// A call that the user of a shell makes: what it came to when a turn got to it, and its lines, which are the answer to it.
#[derive(Debug)]
pub struct Command<P: 'static> {
    pub rule: &'static Rule<P>,
    pub values: Vec<Option<Data>>,
    pub reply: Option<Reply>,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub answer: Vec<String>,
    pub refused: Option<&'static str>,
}

impl<P: Program> Call<P> for Command<P> {
    fn reads(&self) -> bool {
        !self.rule.writes
    }

    fn make(&mut self, m: &mut P, live: Option<&Live<P>>) -> Result<(), Halt> {
        let values: Vec<Option<&Data>> = self.values.iter().map(Option::as_ref).collect();
        let refused = reply(self.rule, &values, m, live)?.err().map(|refusal| refusal.name);
        self.reply = Some(Reply { answer: Vec::new(), refused });
        Ok(())
    }

    fn said(&mut self, lines: Vec<String>) -> Vec<String> {
        match &mut self.reply {
            Some(reply) => {
                reply.answer = lines;
                Vec::new()
            }
            None => lines,
        }
    }
}

/// The reply of a rule that is called from outside, through the engine where there is one.
pub fn reply<P: Program>(
    rule: &'static Rule<P>,
    values: &[Option<&Data>],
    m: &mut P,
    live: Option<&Live<P>>,
) -> Result<Result<Data, Refusal>, Halt> {
    settle(match live {
        Some(live) => (live.call)(m, rule, values),
        None => (rule.call)(m, values),
    })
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

/// The world as the last turn left it, and what the store holds of it.
#[derive(Debug)]
struct Known<P> {
    held: Held<P>,
    /// The bytes of the store; none where there was none.
    bytes: Option<Vec<u8>>,
    /// The time in them.
    at: Time,
    /// What a turn can change beside the time, as they have it.
    beside: Option<(Vec<u8>, Vec<Data>)>,
}

#[derive(Debug)]
pub struct Turns<'a, P: Program> {
    app: &'a App<P>,
    /// How long a turn waits for others that use the store.
    patience: Duration,
    /// Of an app without a store the only one there is; else good as long as the file is the one it was.
    known: Option<Known<P>>,
    /// What the file was when the last turn let go of it.
    mark: Option<Mark>,
    pub calls: Calls<P>,
}

impl<'a, P: Program> Turns<'a, P> {
    /// `told` hears of each reply from the outside, and gives it to `calls` before the next turn.
    pub fn of(app: &'a App<P>, patience: Duration, told: Told) -> Self {
        Turns { app, patience, known: None, mark: None, calls: Calls::of(app.waits, told) }
    }

    /// Takes out so many lines that were said, then does what is due, then what the replies make ready, then each of `calls`
    /// with what that makes ready. `last` runs before the lock is let go, and is told what is left. What it takes of the
    /// calls to the outside is made by `calls.go_out()`.
    pub fn take(
        &mut self,
        calls: &mut [&mut dyn Call<P>],
        said: usize,
        last: impl FnOnce(&Left),
    ) -> Result<Left, Failure> {
        let taken = |app: &App<P>, held: &mut Held<P>, outside: &mut Calls<P>| {
            held.lines.drain(..said.min(held.lines.len()));
            app.perform(held, outside, calls)
        };
        self.hold(true, taken, last)
    }

    /// From here on a turn waits so long for others that use the store.
    pub fn wait_for(&mut self, patience: Duration) {
        self.patience = patience;
    }

    /// Takes out so many lines, for they were sent, and does nothing else.
    pub fn sent(&mut self, count: usize, last: impl FnOnce(&Left)) -> Result<Left, Failure> {
        let taken = |app: &App<P>, held: &mut Held<P>, _: &mut Calls<P>| {
            let now = app.now(held)?;
            held.lines.drain(..count.min(held.lines.len()));
            app.left(held, now, 0, None)
        };
        self.hold(true, taken, last)
    }

    /// Makes a call that only reads. False when something is due, ready or not sent, which goes first; or when it has said a
    /// line that is not its answer, for that is kept by the write of a turn. Whoever `stays` sends in its own time what is not
    /// sent, and answers meanwhile.
    pub fn look(&mut self, call: &mut dyn Call<P>, stays: bool) -> Result<bool, Failure> {
        let looked = |app: &App<P>, held: &mut Held<P>, outside: &mut Calls<P>| {
            let now = app.now(held)?;
            let said = held.lines.len();
            if said > 0 && !stays || outside.is_idle(held, app.store.as_ref())? {
                return Ok(false);
            }
            if let Some(live) = &app.waits.live {
                if (live.is_busy)(&mut held.m, now)? {
                    return Ok(false);
                }
                (live.reach)(&mut held.m, now)?;
            }
            app.attempt(held, call, |_, _| Ok(()))?;
            let is_made = held.lines.len() == said;
            held.lines.truncate(said);
            Ok(is_made)
        };
        self.hold(false, looked, |_| {})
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
        body: impl FnOnce(&App<P>, &mut Held<P>, &mut Calls<P>) -> Result<T, Failure>,
        last: impl FnOnce(&T),
    ) -> Result<T, Failure> {
        let before = self.calls.before();
        let done = self.locked(writes, body, last);
        if done.is_err() {
            self.calls.go_back(before);
        }
        done
    }

    fn locked<T>(
        &mut self,
        writes: bool,
        body: impl FnOnce(&App<P>, &mut Held<P>, &mut Calls<P>) -> Result<T, Failure>,
        last: impl FnOnce(&T),
    ) -> Result<T, Failure> {
        let app = self.app;
        // Gone until the turn has come to its end.
        let mut known = self.known.take();
        let Some(store) = &app.store else {
            let mut known = match known {
                Some(known) => known,
                None => Known { held: app.begin()?, bytes: None, at: Time(0), beside: None },
            };
            let value = body(app, &mut known.held, &mut self.calls)?;
            known.held.begins = false;
            self.known = Some(known);
            return Ok(value);
        };
        // The file is replaced whole, so whoever only reads needs nobody to wait while it is the same.
        let is_known = known.is_some() && !self.is_changed();
        let _lock = match (writes || !is_known).then(|| store.lock(writes, self.patience)).transpose() {
            Ok(lock) => lock,
            Err(why) => {
                self.known = known;
                return Err(why.into());
            }
        };
        if self.is_changed() {
            known = None;
        }
        let mut known = match known {
            Some(known) => known,
            None => self.read(store)?,
        };
        let mark = undo::open(&mut known.held.m);
        let value = body(app, &mut known.held, &mut self.calls)?;
        let stands = !writes || self.write(store, &mut known)?;
        undo::close(&mut known.held.m, mark, stands)?;
        if writes {
            last(&value);
        }
        // A world that has not begun in the store begins anew.
        self.known = Some(known).filter(|known| !known.held.begins);
        Ok(value)
    }

    fn read(&mut self, store: &Store) -> Result<Known<P>, Failure> {
        let App { manifest, waits, .. } = self.app;
        let mut held = self.app.begin()?;
        let mark = store.mark();
        let bytes = store.bytes()?;
        if let Some(bytes) = &bytes {
            form::load(manifest, waits, &mut held, bytes)?;
        }
        self.mark = mark;
        let beside = if held.begins { None } else { form::beside(manifest, waits, &held) };
        Ok(Known { at: self.app.time_of(&held), held, bytes, beside })
    }

    /// Writes the world when more than the time is another than in the store, or the store is far behind.
    /// Whether what it did stands: what is in no store is not kept, for another process would not know of it.
    fn write(&mut self, store: &Store, known: &mut Known<P>) -> Result<bool, Failure> {
        let App { manifest, waits, .. } = self.app;
        let (now, beside) = (self.app.time_of(&known.held), form::beside(manifest, waits, &known.held));
        if beside.is_some() && beside == known.beside && now.0 - known.at.0 < BEHIND.0 {
            return Ok(false);
        }
        let new = form::dump(manifest, waits, &known.held)?;
        if known.bytes.as_deref() != Some(new.as_slice()) {
            store.replace(&new)?;
        }
        self.mark = store.mark();
        known.held.begins = false;
        (known.bytes, known.at, known.beside) = (Some(new), now, beside);
        Ok(true)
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

    fn perform(
        &self,
        held: &mut Held<P>,
        outside: &mut Calls<P>,
        calls: &mut [&mut dyn Call<P>],
    ) -> Result<Left, Failure> {
        let now = self.now(held)?;
        let live = self.waits.live.as_ref();
        let since = live.map(|live| (live.next)(&mut held.m)).transpose()?.flatten();
        let (mut room, mut fell) = (MOST, 0);
        self.go_on(&mut held.m, &mut held.lines, now, &mut room, &mut fell)?;
        if let Some(live) = live.filter(|_| room > 0) {
            (live.reach)(&mut held.m, now)?;
            outside.arrive(held)?;
            self.go_on(&mut held.m, &mut held.lines, now, &mut room, &mut fell)?;
        }
        for call in calls {
            if room == 0 {
                break;
            }
            room -= 1;
            self.attempt(held, *call, |m, lines| self.go_on(m, lines, now, &mut room, &mut fell))?;
        }
        outside.take(held, self.store.as_ref())?;
        self.left(held, now, fell, since)
    }

    /// Makes the call, then what it makes ready. One that is told of a stop is undone by it, and nothing else is; a panic
    /// is one.
    fn attempt(
        &self,
        held: &mut Held<P>,
        call: &mut dyn Call<P>,
        go_on: impl FnOnce(&mut P, &mut Vec<String>) -> Result<(), Halt>,
    ) -> Result<(), Failure> {
        let Held { m, lines, .. } = held;
        let outside = self.waits.calls.as_ref();
        let (before, out) = (lines.len(), outside.map(|o| (o.calls)(m).clone()));
        let made = undo::caught(m, |m| {
            call.make(m, self.waits.live.as_ref())?;
            lines.extend(call.said(self.said(m)));
            go_on(m, lines)
        });
        let Err(halt) = made else { return Ok(()) };
        lines.truncate(before);
        if let (Some(outside), Some(out)) = (outside, out) {
            *(outside.calls_mut)(m) = out;
        }
        match halt.why() {
            Why::Stop { code, .. } | Why::Blocked { code, .. } if call.stopped(code) => Ok(()),
            _ => Err(halt.into()),
        }
    }

    /// Does what is ready and what is due while there is room. What is said is kept until somebody has sent it.
    fn go_on(
        &self,
        m: &mut P,
        lines: &mut Vec<String>,
        now: Time,
        room: &mut usize,
        fell: &mut usize,
    ) -> Result<(), Halt> {
        let Some(live) = &self.waits.live else { return Ok(()) };
        while *room > 0 {
            let Some(did) = (live.advance)(m, now)? else { break };
            *room -= 1;
            *fell += usize::from(did == Did::Fell);
            lines.extend(self.said(m));
        }
        Ok(())
    }

    /// The lines that were sent since the last look.
    fn said(&self, m: &mut P) -> Vec<String> {
        let out = self.waits.kept.iter().find(|k| k.library == "cli" && k.handler == "out" && k.name == "sent");
        match out.map(|out| (out.take)(m)) {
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
