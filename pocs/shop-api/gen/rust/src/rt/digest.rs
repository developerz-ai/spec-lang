//! What a passing check saw, as 16 hex digits, so that two implementations agree on values and not only on verdicts:
//! FNV-1a, 64 bits, over one line per value. Which lines, in which order: `scripts/corpus/README.md` of spec-lang.
//!
//! A test's steps are where its values are, so the lines are given from inside them: [`record`] listens while it runs
//! a body, and outside of it a line goes nowhere.

use super::program::Program;
use super::{Failure, Show};
use std::cell::Cell;

/// The digest of no lines.
pub const EMPTY: u64 = 0xcbf2_9ce4_8422_2325;

thread_local! {
    static LISTENING: Cell<Option<u64>> = const { Cell::new(None) };
}

fn line(text: &str) {
    if let Some(h) = LISTENING.get() {
        let byte = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        LISTENING.set(Some(byte(text.bytes().fold(h, byte), b'\n')));
    }
}

/// Runs `f` and digests its lines after the ones `from` stands for. A run inside a run has its own lines.
pub fn record<T>(from: u64, f: impl FnOnce() -> T) -> (T, u64) {
    let outer = LISTENING.replace(Some(from));
    let value = f();
    let digest = LISTENING.replace(outer).unwrap_or(from);
    (value, digest)
}

/// Runs `f` and drops its lines.
pub fn unheard<T>(f: impl FnOnce() -> T) -> T {
    let outer = LISTENING.replace(None);
    let value = f();
    LISTENING.set(outer);
    value
}

/// `<name> = <value>`: a parameter of a test or a law, a state of an end world.
pub fn value(name: &str, value: &impl Show) {
    if LISTENING.get().is_some() {
        line(&format!("{name} = {}", value.show()));
    }
}

/// `<reply>`: what a step or a row gave.
pub fn reply<T: Show>(got: &Result<T, Failure>) {
    if LISTENING.get().is_some() {
        line(&got.as_ref().map_or_else(Show::show, Show::show));
    }
}

/// The end of a test that a `@cases` row runs: its world, then what its body gave.
pub fn row<P: Program, T: Show>(m: &P, got: &Result<T, Failure>) {
    P::digest_world(m.world());
    reply(got);
}

/// `<step>`: one call of a trace.
pub fn shown(step: &impl Show) {
    if LISTENING.get().is_some() {
        line(&step.show());
    }
}
