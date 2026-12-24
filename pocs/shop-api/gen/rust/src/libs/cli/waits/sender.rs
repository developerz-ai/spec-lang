//! Who sends the lines of what waits. They are in the store until they were sent, and one process sends at a time: none
//! is lost, and one comes twice only when its sender is killed between the two.

use super::turn::{Call, Left, Turns};
use crate::libs::cli::shell::Failure;
use crate::libs::cli::store::lock::{Lock, PATIENCE};
use crate::libs::cli::store::{Store, StoreError};
use crate::rt::program::Program;
use std::io::{ErrorKind, Write};
use std::time::Duration;

#[derive(Debug)]
pub struct Sender<'a, P: Program> {
    pub turns: Turns<'a, P>,
    store: Option<&'a Store>,
    /// The lock of `<path>.out.lock`; none while another process has it.
    place: Option<Lock>,
    stays: bool,
}

impl<'a, P: Program> Sender<'a, P> {
    pub fn of(turns: Turns<'a, P>, store: Option<&'a Store>) -> Self {
        Sender { turns, store, place: None, stays: false }
    }

    /// Takes the place for as long as the process lives.
    pub fn stay(&mut self) -> Result<(), Failure> {
        self.stays = true;
        self.place = self.store.map(|s| s.sender(PATIENCE)).transpose()?;
        Ok(())
    }

    /// A turn of the app; it is the sender after it when there is something to send and nobody else is.
    pub fn turn(&mut self, calls: &mut [&mut dyn Call<P>]) -> Result<Left, Failure> {
        let (store, place) = (self.store, &mut self.place);
        self.turns.take(calls, |left| {
            if let Some(store) = store.filter(|_| place.is_none() && !left.lines.is_empty()) {
                *place = store.sender(Duration::ZERO).ok();
            }
        })
    }

    /// Sends what the last turn left, and what others left meanwhile, unless another process does.
    pub fn send(&mut self, mut lines: Vec<String>) -> Result<(), Failure> {
        if self.store.is_some() && self.place.is_none() {
            return Ok(());
        }
        while !lines.is_empty() {
            say(&lines)?;
            lines = self.sent(lines.len())?;
        }
        Ok(())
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
                // They were sent, so they have to go, however long others are at the store.
                Err(Failure::Store(StoreError::Contended)) => {}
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
