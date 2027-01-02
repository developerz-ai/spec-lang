//! `E-VACUOUS` for a time that no trace of a law came to: who is told, and that what the warning says to do helps.

#![allow(clippy::unwrap_used)]

use spec_lang_cache::{Cache, Store};
use spec_lang_diag::Diag;
use spec_lang_testing::Config;
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::{Overlay, Project};
use std::fs;
use std::path::Path;

/// `STAY`, `EVERY` and `STARTS` are put in. Four days is what the law says.
const LOCKER: &str = "
const stay: Time = STAY;
state put_in: Map[1..=2, Time];
@guard(not (door in put_in) else Taken)
rule put(door: 1..=2) = { put_in[door] = now(); }
@on(every(EVERY))
rule send_back() = {
  for door in put_in.keys { if put_in[door] + stay <= now() { put_in.remove(door); } }
}
test it_is_in = { put(1); }
test it_waits = { put(1); clock.advance(stay - 1min); }
test it_is_gone = { put(1); clock.advance(4d - 1min); }
STARTS
law four_days(t: Trace[put | send_back]) =
  t.steps.all(s => s.event.is(send_back()) implies
    s.before.put_in.keys.all(d => d in s.after.put_in or s.at >= s.before.put_in[d] + 4d));
@given(it_is_in)
law two_doors(t: Trace[put | send_back]) = t.states.all(w => w.put_in.size <= 2);
";

fn locker(stay: &str, every: &str, starts: &str) -> String {
    LOCKER.replace("STAY", stay).replace("EVERY", every).replace("STARTS", starts)
}

/// The names of the checks that are red, and what is said of a time that no trace came to.
fn says(name: &str, program: &str) -> (Vec<String>, Vec<Diag>) {
    says_of(name, program, &[])
}

/// The same when only the checks of `chosen` run, or all where it is empty.
fn says_of(name: &str, program: &str, chosen: &[&str]) -> (Vec<String>, Vec<Diag>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ages-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/m.slg"), program).unwrap();
    let project = Project::open(&dir.join("src")).unwrap();
    let config = Config { jobs: 2, ..Config::default() };
    let run = || {
        let store = Store::On(Cache::at(&dir.join("cache")));
        let mut suite = Suite::of(project.check(&Overlay::new()).unwrap(), false);
        let checks = suite.chosen(&project, chosen, None, &config).unwrap();
        let mut tested = suite.run_some(&checks, config, &store);
        suite.explain(&project, &mut tested, config, &store, None);
        let red = tested.report.checks.iter().filter(|c| c.diag.is_some()).map(|c| c.name.clone()).collect();
        let said = suite.warnings.into_iter().filter(|d| d.message.contains("no trace gets there")).collect();
        (red, said)
    };
    let (first, kept) = (run(), run());
    assert_eq!(format!("{:?}", first.1), format!("{:?}", kept.1), "what is kept says something else");
    first
}

#[test]
fn a_law_whose_traces_end_before_its_time_is_told_and_how_to_get_there() {
    let (red, said) = says("blind", &locker("2d", "1min", "@given(it_is_in)"));
    assert_eq!(red, Vec::<String>::new());
    let [d] = &said[..] else { panic!("{said:?}") };
    assert!(d.message.starts_with("this law asks about 4d, and no trace gets there"), "{}", d.message);
    assert_eq!(d.decl.as_deref(), Some("m.four_days"));
    let notes = d.notes.join("\n");
    for part in [
        "`put_in[door] + stay <= now()`",
        "`two_doors`",
        "`every(1min)` of `send_back`",
        "`clock.advance(stay - 1min)`",
    ] {
        assert!(notes.contains(part), "{part} is not in {notes}");
    }
    // What it says to do shows the mistake, and one minute less than four days does not.
    let (red, _) = says("near", &locker("2d", "1min", "@given(it_waits)"));
    assert_eq!(red, ["m.four_days"]);
    let (red, said) = says("gone", &locker("2d", "1min", "@given(it_is_gone)"));
    assert_eq!((red.len(), said.len()), (0, 1), "{said:?}");
    assert!(said[0].notes.join("\n").contains("`clock.advance(stay - 1min)`"), "{said:?}");
}

#[test]
fn a_law_that_gets_there_is_not_told() {
    // Of the two laws one is enough: what the rule does after that time is seen.
    assert_eq!(says("right", &locker("4d", "1min", "@given(it_waits)")).1.len(), 0);
    assert_eq!(says("slow", &locker("4d", "1h", "@given(it_is_in)")).1.len(), 0);
    // A drawn start may hold a parcel that is old already.
    assert_eq!(says("drawn", &locker("4d", "1min", "")).1.len(), 0);
    // The rule does all that it does in time, and the law allows more.
    assert_eq!(
        says(
            "loose",
            &locker("2min", "1min", "@given(it_is_in)").replace("s.at >= s.before.put_in[d] + 4d", "s.at < 30d")
        )
        .1
        .len(),
        0
    );
}

/// What a rule does in time says nothing of a day that comes whatever the rules do.
#[test]
fn what_a_law_asks_of_the_clock_alone_is_told() {
    let program = |starts: &str, also: &str| {
        let text = locker("2min", "1min", starts).replace("put_in[d] + 4d));", "put_in[d] + 2min));");
        text.replace("t.steps.all(s => s.event", &format!("{also} and t.steps.all(s => s.event"))
    };
    for (i, also) in ["t.states.all(w => w.at < 4d)", "t.steps.all(s => 0s <= s.at < 4d and s.at - 1min < 4d)"]
        .into_iter()
        .enumerate()
    {
        let (red, said) = says(&format!("clock-{i}"), &program("@given(it_is_in)", also));
        assert_eq!(red, Vec::<String>::new());
        let [d] = &said[..] else { panic!("{also}: {said:?}") };
        assert!(d.message.starts_with("this law asks about 4d, and no trace gets there"), "{}", d.message);
        // It is false once that day comes.
        let (red, _) = says(&format!("clock-{i}-there"), &program("@given(it_is_gone)", also));
        assert_eq!(red, ["m.four_days"], "{also}");
    }
}

#[test]
fn a_run_of_some_checks_says_only_what_it_knows() {
    let blind = locker("2d", "1min", "@given(it_is_in)");
    assert_eq!(says_of("own", &blind, &["m.four_days"]).1.len(), 1);
    // Whether another law sees what the rule does after its time nobody has asked.
    assert_eq!(says_of("of-the-rule", &blind, &["m.two_doors"]).1.len(), 0);
}

#[test]
fn a_time_that_was_laid_down_and_the_edge_of_a_flow_count_too() {
    let due = "
type Loan(due: Time, late: Bool);
state loans: Map[1..=2, Loan];
@guard(not (b in loans) else Lent)
rule lend(b: 1..=2) = { loans[b] = Loan(due: now() + 14d, late: false); }
@on(every(1min))
rule remind() = { for b in loans.keys { if now() >= loans[b].due { loans[b].late = true; } } }
test lent = { lend(1); }
@given(lent)
law only_two(t: Trace[lend | remind]) = t.states.all(w => w.loans.values.all(l => l.late implies w.at >= l.due));
";
    let said = says("due", due).1;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].message.starts_with("what this law runs asks about 14d"), "{}", said[0].message);
    let flow = "
type Status = Open | Shut;
type Shop(status: Status);
@edge(Open -> Shut, after: 7d)
flow Life(at: Shop.status);
state shops: Map[1..=2, Shop];
state beats: Int = 0;
@guard(not (n in shops) else Taken)
rule open(n: 1..=2) = { shops[n] = Shop(Open); }
@on(every(1min))
rule beat() = { beats = (beats + 1) mod 5; }
law at_most_two(t: Trace[open | beat]) = t.states.all(w => w.shops.size <= 2);
law beats_are_few(t: Trace[open | beat]) = t.states.all(w => w.beats < 5);
";
    let said = says("flow", flow).1;
    // The law that reads no shop asks nothing of them.
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].decl.as_deref(), Some("m.at_most_two"));
    assert!(said[0].message.contains("asks about 7d"), "{}", said[0].message);
}

#[test]
fn a_length_that_no_time_is_measured_by_is_not_told() {
    let program = "
state asked: List[Time];
state beats: Int = 0;
@guard(after <= 30d else TooLong)
rule ask(after: Time) = { asked = [after]; beats = 0; }
@on(every(1min))
rule beat() = { if now() >= 0s { beats = (beats + 1) mod 5; } }
law short_ones(t: Trace[ask | beat]) = t.states.all(w => w.asked.all(a => a <= 30d));
";
    assert_eq!(says("length", program).1.len(), 0);
}
