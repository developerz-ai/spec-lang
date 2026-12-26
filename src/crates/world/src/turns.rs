//! How much may follow one call before it is taken for something without an end, and what is said of it then.

use std::collections::BTreeSet;

/// The most turns that may follow one call: a delivery, an attempt of a run, or something that fell due while the call
/// waited.
pub const MOST: u32 = 100_000;

/// Who keeps it going is asked in so many turns at the end: everyone whose turn leaves as much under way, deliveries that
/// wait and runs that have not ended, as there was before it. A circle comes round in them.
pub const LAST: u32 = 1_000;

/// What is said when there would be more than [`MOST`]. `names`: who keeps it going.
pub fn endless(names: &BTreeSet<String>) -> String {
    format!("{}: {MOST} turns followed one call", go_on(names))
}

/// Who keeps something going, in words.
pub(crate) fn go_on(names: &BTreeSet<String>) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match names.split_last() {
        None => "what waits does not come to an end".to_string(),
        Some((one, [])) => format!("{one} starts again and again"),
        Some((last, others)) => format!("{} and {last} start each other again and again", others.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_names_who_goes_on() {
        let said = |names: &[&str]| endless(&names.iter().map(ToString::to_string).collect());
        assert_eq!(said(&["m.a"]), "`m.a` starts again and again: 100000 turns followed one call");
        assert_eq!(
            said(&["m.a", "m.b", "m.c"]),
            "`m.a`, `m.b` and `m.c` start each other again and again: 100000 turns followed one call"
        );
        assert_eq!(said(&[]), "what waits does not come to an end: 100000 turns followed one call");
    }
}
