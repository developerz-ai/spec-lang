//! What WebAssembly exports. The host writes its question into this module's
//! input buffer and reads the answer from its output buffer:
//!
//! 1. `play_input(n)` makes room for `n` bytes and gives their address; the host
//!    writes the program there, `path NUL text NUL path NUL text`, in UTF-8.
//! 2. `play_open()`, then `play_run(unit, traces)`, `play_replay(unit)`,
//!    `play_mends(unit)`, `play_breaks()` or `play_try(edit)`: each gives the
//!    length of its answer, JSON in UTF-8.
//! 3. `play_output()` gives the address of the answer, valid until the next call.
//!
//! The prefix keeps a native build from replacing a symbol of its C library,
//! `open` for one.
//!
//! The one thing here that the workspace's lints refuse is the attribute that
//! exports a symbol. There is no `unsafe` block: both buffers are owned here,
//! and only their addresses go out.
#![allow(unsafe_code)]

use crate::session::{Session, Source, open};
use spec_lang_wire::Json;
use std::cell::RefCell;

#[derive(Default)]
struct Host {
    input: Vec<u8>,
    output: String,
    sources: Vec<Source>,
    session: Option<Session>,
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::default();
}

fn answer(f: impl FnOnce(&mut Host) -> Json) -> usize {
    HOST.with_borrow_mut(|h| {
        h.output = f(h).to_string();
        h.output.len()
    })
}

/// The files in the input buffer.
fn files(input: &[u8]) -> Vec<Source> {
    let text = String::from_utf8_lossy(input);
    let parts: Vec<&str> = text.split('\0').collect();
    parts.as_chunks::<2>().0.iter().map(|[path, text]| (path.to_string(), text.to_string())).collect()
}

#[unsafe(no_mangle)]
extern "C" fn play_input(len: usize) -> *mut u8 {
    HOST.with_borrow_mut(|h| {
        h.input = vec![0; len];
        h.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
extern "C" fn play_output() -> *const u8 {
    HOST.with_borrow(|h| h.output.as_ptr())
}

/// [`crate::session::open`] the program in the input buffer.
#[unsafe(no_mangle)]
extern "C" fn play_open() -> usize {
    answer(|h| {
        h.sources = files(&h.input);
        let (session, opened) = open(&h.sources);
        h.session = session;
        opened
    })
}

/// [`Session::run`], with 0 for as many traces as `spec-lang test`; `null` when no program is open.
#[unsafe(no_mangle)]
extern "C" fn play_run(unit: usize, traces: u32) -> usize {
    answer(|h| h.session.as_ref().map_or(Json::Null, |s| s.run(unit, (traces > 0).then_some(traces))))
}

/// [`Session::replay`]; `null` when there is nothing to step through.
#[unsafe(no_mangle)]
extern "C" fn play_replay(unit: usize) -> usize {
    answer(|h| h.session.as_ref().map_or(Json::Null, |s| s.replay(unit)))
}

/// [`crate::mends::mends`] of a unit of the program last opened; none when it has errors.
#[unsafe(no_mangle)]
extern "C" fn play_mends(unit: usize) -> usize {
    answer(|h| h.session.as_ref().map_or(Json::Arr(Vec::new()), |s| crate::mends::mends(&h.sources, s, unit)))
}

/// [`crate::breaks::breaks`] of the program last opened; none when it has errors.
#[unsafe(no_mangle)]
extern "C" fn play_breaks() -> usize {
    answer(|h| h.session.as_ref().map_or(Json::Arr(Vec::new()), crate::breaks::breaks))
}

/// [`crate::breaks::tried`]; `null` when there is no such edit.
#[unsafe(no_mangle)]
extern "C" fn play_try(edit: usize) -> usize {
    answer(|h| h.session.as_ref().map_or(Json::Null, |s| crate::breaks::tried(&h.sources, s, edit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_is_pairs_of_path_and_text() {
        assert_eq!(
            files("a.slg\0x\0b/c.slg\0".as_bytes()),
            [("a.slg".into(), "x".into()), ("b/c.slg".into(), "".into())]
        );
        assert!(files(b"").is_empty());
    }

    #[test]
    fn an_answer_stays_readable_until_the_next_call() {
        play_input(0);
        assert_eq!(play_open(), HOST.with_borrow(|h| h.output.len()));
        assert_eq!(play_run(7, 0), 4, "null: no such unit");
    }
}
