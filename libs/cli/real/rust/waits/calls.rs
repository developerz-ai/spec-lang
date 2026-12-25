//! The calls to the outside that this process makes, each on a thread of its own: made when the turn that wrote them has
//! let go, and answered in a later one. `libs/cli/real/README.md` says it for every language.

use super::threads;
use super::turn::Held;
use crate::libs::cli::shell::{Failure, emit};
use crate::libs::cli::store::lock::Lock;
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::data::Data;
use crate::rt::live::{Ask, Came, Key, Outgoing, Run, Waits};
use crate::rt::program::Program;
use crate::rt::{Int, stop};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread::Builder;

/// How many calls of one process are out at a time.
const MOST: usize = 32;

/// Which call a reply is for. No two of a process have the same: one that a run dropped and asked again is another.
pub type Ticket = u64;

/// Told of each reply, on the thread that made the call.
pub type Told = Arc<dyn Fn(Ticket, Came) + Send + Sync>;

pub struct Calls<P: Program> {
    waits: &'static Waits<P>,
    told: Told,
    /// The number of this process among those that make calls, and the lock that says that it lives.
    own: Option<(Int, Lock)>,
    out: Vec<Flight>,
    /// Taken by the turn that has the lock, and made when it has let go.
    taken: Vec<Order>,
    /// The numbers of others by whom a call is out.
    others: Vec<Int>,
    last: Ticket,
    is_closed: bool,
}

/// A call of this process that is out, and its reply when it is there.
#[derive(Clone)]
struct Flight {
    ticket: Ticket,
    run: Run,
    step: Vec<Int>,
    came: Option<Came>,
}

/// What a turn may change of the calls of a process.
pub(super) struct Before {
    out: Vec<Flight>,
    taken: usize,
    others: Vec<Int>,
}

struct Order {
    ticket: Ticket,
    ask: &'static Ask,
    key: Key,
    args: Vec<Data>,
}

impl<P: Program> std::fmt::Debug for Calls<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calls").field("own", &self.own).field("out", &self.out.len()).finish_non_exhaustive()
    }
}

impl<P: Program> Calls<P> {
    pub fn of(waits: &'static Waits<P>, told: Told) -> Self {
        Calls {
            waits,
            told,
            own: None,
            out: Vec::new(),
            taken: Vec::new(),
            others: Vec::new(),
            last: 0,
            is_closed: false,
        }
    }

    /// Whether a call of this process has no reply yet, or one that no turn has seen.
    pub fn is_out(&self) -> bool {
        !self.out.is_empty()
    }

    /// Whether a turn has something to do: a reply is there, or the maker of a call has died. Where nobody can look, it
    /// lives.
    pub fn is_ready(&self, store: Option<&Store>) -> bool {
        let has_died = |store: &Store| self.others.iter().any(|other| matches!(store.maker(*other), Ok(Some(_))));
        self.out.iter().any(|f| f.came.is_some()) || self.has_room() && store.is_some_and(has_died)
    }

    /// Makes no new call from here on.
    pub fn close(&mut self) {
        self.is_closed = true;
    }

    /// A reply came, which the next turn takes.
    pub fn keep(&mut self, ticket: Ticket, came: Came) {
        self.out.iter_mut().filter(|f| f.ticket == ticket).for_each(|f| f.came = Some(came.clone()));
    }

    pub(super) fn before(&self) -> Before {
        Before { out: self.out.clone(), taken: self.taken.len(), others: self.others.clone() }
    }

    /// The turn is not written, so nothing of it has been: what it took and heard is there for the next.
    pub(super) fn go_back(&mut self, Before { out, taken, others }: Before) {
        (self.out, self.others) = (out, others);
        self.taken.truncate(taken);
    }

    fn has_room(&self) -> bool {
        !self.is_closed && self.out.len() < MOST
    }

    /// Gives the replies to the runs that wait for them.
    pub(super) fn arrive(&mut self, held: &mut Held<P>) -> Result<(), Failure> {
        let Some(outside) = &self.waits.calls else { return Ok(()) };
        for flight in &self.out {
            let Some(came) = &flight.came else { continue };
            let calls = (outside.calls_mut)(&mut held.m);
            let by = self.own.as_ref().map(|(own, _)| *own);
            // It is gone when another process has done what the run needed no reply for.
            let Some(call) = calls.out.iter_mut().find(|c| flight.is(c) && c.by == by) else { continue };
            let ask = &self.waits.asks[call.ask];
            if came.as_ref().is_some_and(|value| !(ask.result.admits)(value)) {
                return Err(stop("E-CLAIM", format!("`{}` gave a value that is not of its type", ask.name)).into());
            }
            call.came = Some(came.clone());
            (outside.rouse)(&mut held.m, flight.run)?;
        }
        Ok(())
    }

    /// Whether a call is out that nobody makes.
    pub(super) fn is_idle(&self, held: &Held<P>, store: Option<&Store>) -> Result<bool, StoreError> {
        let (Some(outside), Some(store)) = (&self.waits.calls, store) else { return Ok(false) };
        let mut makers = Makers::of(store, self.own.as_ref());
        for call in &(outside.calls)(&held.m).out {
            if !makers.has(call.by)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Takes what nobody makes, as far as there is room: this process makes it when the turn is written.
    pub(super) fn take(&mut self, held: &mut Held<P>, store: Option<&Store>) -> Result<(), Failure> {
        let (Some(outside), Some(store)) = (&self.waits.calls, store) else { return Ok(()) };
        let own = self.own.as_ref().map(|(own, _)| *own);
        let calls = &(outside.calls)(&held.m).out;
        // A run that has taken a reply waits for it no more. One that the turn had no room for hears it in the next.
        self.out.retain(|f| calls.iter().any(|c| f.is(c) && c.by == own));
        let mut free = Vec::new();
        let mut makers = Makers::of(store, self.own.as_ref());
        for (at, call) in calls.iter().enumerate() {
            let is_made = if call.by == own && own.is_some() {
                // A process that had the number before this one is dead.
                self.out.iter().any(|f| f.is(call))
            } else {
                makers.has(call.by)?
            };
            if !is_made {
                let ask = &self.waits.asks[call.ask];
                if ask.params.iter().zip(&call.args).any(|(p, arg)| !(p.ty.admits)(arg)) {
                    let why = format!("`{}` is asked with a value that is not of its type", ask.name);
                    return Err(stop("E-CLAIM", why).into());
                }
                free.push(at);
            }
        }
        self.others = makers.living();
        if self.is_closed || free.is_empty() {
            return Ok(());
        }
        if self.own.is_none() {
            self.own = Some(store.new_maker()?);
        }
        let own = self.own.as_ref().map(|(own, _)| *own);
        for at in free.into_iter().take(MOST.saturating_sub(self.out.len())) {
            let call = &mut (outside.calls_mut)(&mut held.m).out[at];
            call.by = own;
            let Outgoing { run, step, ask, args, .. } = call.clone();
            let task = self.waits.tasks[run.task].qualified;
            let key = (outside.key)(&mut held.m, run)?.ok_or(StoreError::Unreadable)?;
            let place: Vec<String> = step.iter().map(Int::to_string).collect();
            self.last += 1;
            let key = Key { run: format!("{task}/{key}/{}", place.join(".")), store: (outside.store)(&held.m) };
            self.taken.push(Order { ticket: self.last, ask: &self.waits.asks[ask], key, args });
            self.out.push(Flight { ticket: self.last, run, step, came: None });
        }
        Ok(())
    }

    /// Makes what the last turn took. Whoever calls this has let go of the lock.
    pub fn go_out(&mut self) {
        for Order { ticket, ask, key, args } in self.taken.drain(..) {
            let told = Arc::clone(&self.told);
            let lost = Arc::clone(&self.told);
            let begun = threads::begin(Builder::new(), move || {
                // One that panics has said why, and gave no reply.
                let came = catch_unwind(AssertUnwindSafe(|| (ask.make)(ask.name, &key, args))).unwrap_or(None);
                told(ticket, came);
            });
            if let Err(why) = begun {
                emit(&mut std::io::stderr(), &format!("error: {}: {why}\n", ask.name));
                lost(ticket, None);
            }
        }
    }
}

impl Flight {
    fn is(&self, call: &Outgoing) -> bool {
        (self.run, &self.step) == (call.run, &call.step)
    }
}

/// Which processes that make calls live, as far as somebody has asked.
struct Makers<'a> {
    store: &'a Store,
    lives: BTreeMap<Int, bool>,
    own: Option<Int>,
}

impl<'a> Makers<'a> {
    fn of(store: &'a Store, own: Option<&(Int, Lock)>) -> Self {
        Makers { store, lives: BTreeMap::new(), own: own.map(|(own, _)| *own) }
    }

    /// Whether somebody who lives makes the call.
    fn has(&mut self, by: Option<Int>) -> Result<bool, StoreError> {
        let Some(by) = by else { return Ok(false) };
        if self.own == Some(by) {
            return Ok(true);
        }
        if let Some(lives) = self.lives.get(&by) {
            return Ok(*lives);
        }
        let lives = self.store.maker(by)?.is_none();
        self.lives.insert(by, lives);
        Ok(lives)
    }

    fn living(self) -> Vec<Int> {
        self.lives.into_iter().filter(|(_, lives)| *lives).map(|(n, _)| n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Calls, Store};
    use crate::manifest::WAITS;
    use std::fs;
    use std::sync::Arc;

    /// The maker of a call has died when its lock is free. Where nobody can look, it lives.
    #[test]
    fn a_maker_that_nobody_can_look_at_lives() {
        let dir = std::env::temp_dir().join(format!("spec-lang-cli-calls-{}", std::process::id()));
        assert!(fs::create_dir_all(&dir).is_ok());
        let store = Store::at(dir.join("store"));
        let mut calls = Calls::of(&WAITS, Arc::new(|_, _| ()));
        calls.others = vec![7];
        assert!(calls.is_ready(Some(&store)));
        let lock = dir.join("store.call.7.lock");
        assert!(fs::remove_file(&lock).is_ok() && fs::create_dir(&lock).is_ok());
        assert!(!calls.is_ready(Some(&store)));
        assert!(fs::remove_dir_all(&dir).is_ok());
    }
}
