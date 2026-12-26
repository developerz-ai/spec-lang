//! What a run may take of the memory. A trace keeps the world after each of its steps, so what a step has not changed must
//! be in memory once and not once for each world. A call inside of thousands of others says once where it stands.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

/// The clock moves, and 10,000 deliveries follow each hour of it, each with a line more in the list. With a list of its own
/// in each world that is 50 million items of 48 bytes for the first hour alone.
const MANY: &str = "state log: List[Text];\n\
    event tick(n: Int);\n\
    @on(every(1h))\nrule hourly() = { tick.emit(10000); }\n\
    @on(tick)\nrule more(n: Int) = { log.push(\"tick\"); if n > 1 { tick.emit(n - 1); } }\n\
    law not_too_long(t: Trace[hourly]) = t.states.all(w => w.log.size <= 100000);\n";

/// One list of nine million items: 432 MB.
const LONG: &str = "test long = { assert (1..=9000000).list.size == 9000000; }\n";

/// Two of each that call one another without an end, and one of each that has an end 3,000 calls deep.
const ROUND: &str = "task ping(n: Int) = { pong(n + 1); }\ntask pong(n: Int) = { ping(n + 1); }\n\
    fn tick(n: Int) -> Int = tock(n + 1);\nfn tock(n: Int) -> Int = tick(n + 1);\n\
    state last: Int = 0;\n@uses(last.write)\nrule there(k: Int) = { last = k; back(k + 1); }\n\
    @uses(last.write)\nrule back(k: Int) = { there(k + 1); }\n\
    task falls(k: Int) = { if k > 0 { falls(k - 1); } }\n\
    fn sums(k: Int) -> Int = if k == 0 then 0 else sums(k - 1) + 1;\n\
    @uses(last.write)\nrule sinks(k: Int) = { last = k; if k > 0 { sinks(k - 1); } }\n\
    test tasks = { pong(0); }\ntest functions = { assert tick(0) == 0; }\ntest rules = { there(0); }\n\
    test it_ends = { falls(3000); assert sums(3000) == 3000; sinks(3000); assert last == 0; }\n";

/// What is said of a program by a process that may not map more than 1.75 GiB, of which it reserves the larger part for
/// the stacks of its threads.
fn in_little_room(name: &str, program: &str) -> (bool, String) {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.slg"));
    std::fs::write(&file, program).unwrap();
    let mut test = Command::new("sh");
    test.args(["-c", "ulimit -v 1835008 && exec \"$0\" \"$@\"", env!("CARGO_BIN_EXE_spec-lang"), "test"]).arg(&file);
    let out = test.args(["--no-cache", "--jobs", "1", "--traces", "4", "--steps", "4"]).output().unwrap();
    let said = String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
    (out.status.success(), said)
}

#[test]
fn a_list_that_is_made_at_once_is_there_once() {
    let (is_green, said) = in_little_room("long", LONG);
    assert!(is_green, "{said}");
}

#[test]
fn a_long_list_is_not_there_once_for_each_world() {
    let (is_green, said) = in_little_room("many", MANY);
    assert!(is_green, "{said}");
    // Else no trace came to where it is long.
    let steps = said.split_once("traces of up to ").and_then(|(_, rest)| rest.split(' ').next()?.parse().ok());
    assert!(steps.is_some_and(|steps: u32| steps > 10_000), "{said}");
}

/// The way to a nested call was kept whole at each of them, which took 1.9 GB for the two tasks alone.
#[test]
fn calls_that_never_end_are_named_and_take_no_more_than_their_depth() {
    let (_, said) = in_little_room("round", ROUND);
    for ring in [
        "`round.ping` calls `round.pong` calls `round.ping`",
        "`round.tick` calls `round.tock` calls `round.tick`",
        "`round.there` calls `round.back` calls `round.there`",
    ] {
        assert!(
            said.contains(&format!("error[E-RUNTIME]: {ring}: the evaluation is nested 30000 deep")),
            "{ring}: {said}"
        );
    }
    assert!(said.contains("4 checks: 1 passed, 3 failed"), "{said}");
}
