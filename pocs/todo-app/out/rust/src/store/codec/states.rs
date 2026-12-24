// Projected by hand from the errors of note @store that name a state (docs/contract.md section 2, "Errors"). Stand-in for spec-lang build output; change the spec, not this file.

use super::Unreadable;
use super::cursor::Cursor;

const VERSION: &str = "version";
/// The states this app stores, in the order of the store.
const STATES: [&str; 2] = ["next_no", "tasks"];

/// How many arrays and objects may stand one in another in a state that is not this app's.
const MAX_DEPTH: usize = 64;

/// Why bytes that are no store of this app are one of a later spec-lang, of another app or of another version of it: the
/// format, or the state that only one of the two has. `None` when they are no store at all. Read only once the store was
/// refused, so it costs a good one nothing.
pub(super) fn other(bytes: &[u8]) -> Option<Unreadable> {
    let keys = match keys(bytes) {
        Ok(keys) => keys,
        Err(later @ Unreadable::Later(_)) => return Some(later),
        Err(_) => return None,
    };
    let unknown = keys
        .iter()
        .find(|key| *key != VERSION && !STATES.contains(&key.as_str()));
    let missing = || {
        STATES
            .iter()
            .find(|state| !keys.iter().any(|key| key == *state))
    };
    let why = match unknown {
        Some(key) => Some(format!("unknown state {}", quoted(key))),
        None => missing().map(|state| format!("no state {}", quoted(state))),
    };
    why.map(Unreadable::States)
}

/// The keys of a store whose `version` is 1, in its order.
fn keys(bytes: &[u8]) -> Result<Vec<String>, Unreadable> {
    let mut cursor = Cursor::new(bytes)?;
    let mut version = 0;
    let keys = cursor.any_object(|cursor, key| {
        if key != VERSION {
            return cursor.any(MAX_DEPTH);
        }
        version = cursor.integer()?;
        Ok(())
    })?;
    cursor.end()?;
    match version {
        0 => Err(Unreadable::Version),
        1 => Ok(keys),
        format => Err(Unreadable::Later(format)),
    }
}

/// A name as the store writes a text.
fn quoted(name: &str) -> String {
    let mut out = String::from("\"");
    for c in name.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\0'..='\u{1F}' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
