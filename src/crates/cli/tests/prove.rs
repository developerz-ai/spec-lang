//! What `spec-lang prove` tells somebody who asks for the first time: what there is to have of the answer in its first
//! lines, a reason once, and no name that the program does not have.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::process::Command;

/// A table is free again after an hour; until then nobody else sits at it.
const TABLES: &str = "type Status = Free | Taken;
type Table(no: Int, seats: 1..=8, status: Status);
state tables: Map[Int, Table];
state guests: 0..=100 = 0;

@edge(Free -> Taken, via: sit)
@edge(Taken -> Free, after: 1h)
flow Evening(at: Table.status);

@uses(tables.write)
pub rule sit(no: Int) = { tables[no].status = Taken; }

@uses(guests.write)
@guard(guests + n <= 100 else Full)
pub rule come(n: 1..=8) = { guests = guests + n; }

law who_came_stays(t: Trace[come]) = t.steps.all(s => s.after.guests >= s.before.guests);
law no_table_grows(t: Trace[sit], no: Int) =
  t.steps.all(s => no in s.before.tables implies s.after.tables[no].seats == s.before.tables[no].seats);
law no_table_goes(t: Trace[sit]) = t.steps.all(s => s.after.tables.size == s.before.tables.size);
law ten_at_most(t: Trace[come]) = t.steps.size < 100;
";

#[test]
fn the_first_lines_say_what_there_is_to_have_and_a_reason_stands_once() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-tables");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("rest.slg"), TABLES).unwrap();
    let ran = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("prove").current_dir(&dir).output().unwrap();
    let said = String::from_utf8(ran.stdout).unwrap();
    assert!(ran.status.success(), "{said}");
    let first: Vec<&str> = said.lines().take(2).collect();
    assert!(first[0].starts_with("3 claims: 2 proven, which hold for every input, and "), "{said}");
    assert!(first[0].ends_with(" drawn runs broke none; 1 unknown; 2 pieces not looked into"), "{said}");
    assert_eq!(
        first[1],
        "4 laws: 0 proven; 2 bounded, which hold in every trace of a small world up to a length; 2 only searched, by \
         `spec-lang test`, in 200 traces of up to 40 calls"
    );
    let laws = said.split_once("\nlaw ").unwrap().1.split_once("\n7 branches").unwrap().0;
    assert_eq!(
        laws,
        "rest.who_came_stays  bounded(1 step, 101 values)  ./rest.slg:17:1
  every trace of so many calls was run from every start
  a longer one comes to no other world
  not proven: it does not follow that every step keeps it
  open: rest.come, where it gives a value: it does not follow from what is known, and nobody looks into a write of a \
         state in a program with a `flow` (./rest.slg:15:29)
  nobody can prove that today: `spec-lang test` searches it
law rest.ten_at_most  bounded(3 steps, 101 values)  ./rest.slg:21:1
  every trace of so many calls was run from every start
  not proven: it says something of a trace as a whole
  what `t.states.all(..)` asks of each state and `t.steps.all(..)` of each step can be proven: a law that says it so is \
         looked into
law rest.no_table_grows  unknown  ./rest.slg:18:1
law rest.no_table_goes  unknown  ./rest.slg:20:1
  in its traces something happens that nobody calls: `@edge(Taken -> Free, after: 1h)` of `rest.Evening` \
         (./rest.slg:7:1)
  nobody can prove such a law today: a proof is of calls
  no run of them was made here: `spec-lang test` searches them"
    );
    assert!(!said.contains("kernel."), "{said}");
}

/// Every short trace of it was run, and that is all: what builds a start may run for ever.
#[test]
fn a_law_that_was_run_in_a_small_world_is_not_said_to_have_no_run() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-ran");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let program = "\
state n: 0..=3 = 0;
state is_on: Bool = false;
fn many(k: 0..=3) -> 0..=3 = if k == 0 then 0 else many(k - 1);
@guard(not is_on else Busy)
rule turn() = { is_on = true; }
rule set(k: 0..=3) = { n = many(k); }
law whole(t: Trace[turn]) = t.steps.size <= 1 or t.states.first.is_on or t.states.last.is_on;
";
    fs::write(dir.join("rest.slg"), program).unwrap();
    let ran = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("prove").current_dir(&dir).output().unwrap();
    let said = String::from_utf8(ran.stdout).unwrap();
    assert!(said.contains("1 law: 0 proven; 1 unknown\n"), "{said}");
    assert!(said.contains(" is what was run, and of the calls that build a start nothing shows that "), "{said}");
    assert!(!said.contains("was made here"), "{said}");
}
