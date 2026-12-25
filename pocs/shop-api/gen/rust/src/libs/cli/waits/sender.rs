//! Who sends the lines of what waits. They are in the store until they were sent, and one process sends at a time: none
//! is lost, and one comes twice only when its sender is killed between the two.

use super::turn::{Call, Left, Turns};
use crate::libs::cli::shell::Failure;
use crate::libs::cli::store::lock::{Lock, PATIENCE};
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::program::Program;
use std::io::{ErrorKind, Write};
use std::time::{Duration, Instant};

/// How long it tries for the place before it looks whether it is told to end.
const TRY: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub struct Sender<'a, P: Program> {
    pub turns: Turns<'a, P>,
    store: Option<&'a Store>,
    /// The lock of `<path>.out.lock`; none while another process has it.
    place: Option<Lock>,
    stays: bool,
    /// So many of the kept lines, the first, were sent and are there still, for the store took no write.
    said: usize,
}

impl<'a, P: Program> Sender<'a, P> {
    pub fn of(turns: Turns<'a, P>, store: Option<&'a Store>) -> Self {
        Sender { turns, store, place: None, stays: false, said: 0 }
    }

    /// Takes the place for as long as the process lives. Whoever is told to end while it waits for the place goes
    /// without it.
    pub fn stay(&mut self, is_told: impl Fn() -> bool) -> Result<(), Failure> {
        self.stays = true;
        let Some(store) = self.store else { return Ok(()) };
        let end = Instant::now() + PATIENCE;
        while self.place.is_none() && !is_told() {
            match store.sender(TRY) {
                Err(StoreError::Contended) if Instant::now() < end => {}
                place => self.place = Some(place?),
            }
        }
        Ok(())
    }

    /// A turn of the app, which takes out what was said and is there still; it is the sender after it when there is
    /// something to send and nobody else is.
    pub fn turn(&mut self, calls: &mut [&mut dyn Call<P>]) -> Result<Left, Failure> {
        let (store, place) = (self.store, &mut self.place);
        let left = self.turns.take(calls, self.said, |left| {
            if let Some(store) = store.filter(|_| place.is_none() && !left.lines.is_empty()) {
                *place = store.sender(Duration::ZERO).ok();
            }
        })?;
        self.said = 0;
        Ok(left)
    }

    /// Whoever stayed and was told to end takes out what was said and is there still. For that it waits as long as a command
    /// does; after it, or where the store takes no write, the next one says it again.
    pub fn finish(&mut self) {
        self.turns.wait_for(PATIENCE);
        if self.said > 0 && self.turns.sent(self.said, |_| ()).is_ok() {
            self.said = 0;
        }
    }

    /// Sends what the last turn left, and what others left meanwhile, unless another process does. Whoever stays is given
    /// what the store did not let go of, and comes with it again.
    pub fn send(&mut self, mut lines: Vec<String>) -> Result<Vec<String>, Failure> {
        if self.store.is_some() && self.place.is_none() {
            return Ok(Vec::new());
        }
        while !lines.is_empty() {
            if let Some(new) = lines.get(self.said..).filter(|new| !new.is_empty()) {
                say(new)?;
            }
            self.said = lines.len();
            match self.sent(lines.len()) {
                Err(Failure::Store(StoreError::Unwritable | StoreError::Contended)) if self.stays => return Ok(lines),
                left => lines = left?,
            }
            self.said = 0;
        }
        Ok(lines)
    }

    /// Takes the lines out that were sent; those that are left.
    fn sent(&mut self, count: usize) -> Result<Vec<String>, Failure> {
        loop {
            let (stays, place) = (self.stays, &mut self.place);
            let left = self.turns.sent(count, |left| {
                // Under the store's lock: whoever leaves a line after this finds the place free.
                if left.lines.is_empty() && !stays {
                    *place = None;
                }
            });
            match left {
                Ok(left) => return Ok(left.lines),
                // They were sent, so they have to go, however long others are at the store. Whoever stays has more to do
                // meanwhile.
                Err(Failure::Store(StoreError::Contended)) if !self.stays => {}
                Err(why) => return Err(why),
            }
        }
    }
}

/// Lines on standard output, in one write.
pub fn say(lines: &[String]) -> Result<(), Failure> {
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let mut stdout = std::io::stdout();
    stdout.write_all(text.as_bytes()).and_then(|()| stdout.flush()).map_err(|e| match e.kind() {
        // Whoever read it is gone. The lines that were not sent stay in the store.
        ErrorKind::BrokenPipe => Failure::Stopped("standard output is closed".into()),
        _ => Failure::Stopped(format!("standard output: {e}")),
    })
}
