//! What was always true and stands nowhere: the law that somebody would have wanted is offered, one that is false
//! somewhere is not.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_ir::DeclRef;
use spec_lang_testing::{Config, Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::edit::{Request, propose};
use spec_lang_verbs::laws::{Offer, Offered, laws};
use spec_lang_verbs::test::declarations;
use spec_lang_verbs::{Loaded, Overlay, Project};
use std::path::Path;

struct Program {
    project: Project,
    loaded: Loaded<Checked>,
}

impl Program {
    fn new(name: &str, text: &str) -> Program {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("laws-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.slg"), text).unwrap();
        let project = Project::open(&dir).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        let loaded = project.check(&Overlay::new()).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        Program { project, loaded }
    }

    fn try_laws(&self, config: Config) -> Result<Offered, String> {
        let decls: Vec<DeclRef> = declarations(&self.loaded, &[""; 0]).unwrap();
        laws(&self.project, &self.loaded, &decls, config, &Store::Off, &|_, _| {})
    }

    fn laws(&self) -> Offered {
        self.try_laws(Config::default()).unwrap()
    }

    /// The program with an edit, and the names of its red checks.
    fn with(&self, request: &Request) -> (Loaded<Checked>, Vec<String>) {
        let edits = propose(&self.project, &Overlay::new(), request).unwrap_or_else(|why| panic!("{why:?}")).edits;
        let there = self.project.check(&edits).unwrap_or_else(|s| panic!("{:?}", s.errors()));
        let mut runner = Runner::new(&there.program, Config::default());
        let judged = checks(&there.program.prog).into_iter().map(|c| runner.check(c).check);
        let red = judged.filter(|c| c.status != Status::Pass).map(|c| c.name).collect();
        (there, red)
    }
}

fn says(offered: &Offered) -> Vec<&str> {
    offered.offers.iter().map(|o| o.says.as_str()).collect()
}

fn the<'o>(offered: &'o Offered, name: &str) -> &'o Offer {
    let found = offered.offers.iter().find(|o| o.name == name);
    found.unwrap_or_else(|| panic!("no {name} among {:#?}\n{}", offered.offers, offered.text()))
}

const LEDGER: &str = "
type Person = Ana | Bob | Cleo;
type Cents = Int where self >= 0;

state balance: Map[Person, Cents];

@why(\"somebody pays in\")
@uses(balance[who].write)
pub rule deposit(who: Person, amount: Cents) = {
  balance[who] = (balance[who] else 0) + amount;
}

@why(\"money moves between two accounts, or not at all\")
@uses(balance[from].write, balance[to].write)
@guard(from in balance and to in balance else NoAccount)
@guard(from != to else SameAccount)
@guard(balance[from] >= amount else Insufficient)
pub rule transfer(from: Person, to: Person, amount: Cents) = {
  balance[from] = balance[from] - amount;
  balance[to] = balance[to] + amount;
}

test ana_pays_bob = {
  deposit(Ana, amount: 10);
  deposit(Bob, amount: 0);
  transfer(Ana, to: Bob, amount: 4);
  assert balance[Ana] == 6;
}
";

/// The one test looks at the one side only: that the other gets it is what nobody has said.
#[test]
fn a_transfer_neither_makes_money_nor_loses_it() {
    let program = Program::new("ledger", LEDGER);
    let offered = program.laws();
    let law = the(&offered, "balance_is_conserved");
    assert_eq!(law.says, "the sum of balance never changes, whatever `transfer` does");
    assert_eq!(
        law.law,
        "law balance_is_conserved(t: Trace[transfer]) =\n  t.steps.all(s => s.after.balance.values.sum() == s.before.balance.values.sum());"
    );
    assert!(law.alone > 0 && law.mistake.noticed_by.is_none(), "{law:#?}");
    assert!(law.hard.runs >= 1000 && law.hard.steps == 200 && law.hard.lawful > 0, "{:?}", law.hard);
    // Yes is a law that holds, no a test that is red as long as it does.
    let (_, red) = program.with(&law.yes);
    assert!(red.is_empty(), "{red:?}");
    let (_, red) = program.with(law.no.as_ref().expect("a test of the case"));
    assert_eq!(red, ["m.balance_is_conserved_may_fail"]);
}

#[test]
fn what_is_written_is_not_offered_again() {
    let law = "law kept(t: Trace[transfer]) =
  t.steps.all(it.after.balance.values.sum() == it.before.balance.values.sum());";
    let offered = Program::new("ledger-written", &format!("{LEDGER}{law}\n")).laws();
    assert!(!says(&offered).iter().any(|s| s.contains("sum of balance never changes")), "{:#?}", says(&offered));
}

/// Nothing short says of one step what this law asks, so the test for no asks for what the last call left.
#[test]
fn a_law_that_speaks_of_a_call_has_a_test_for_no() {
    let stock = "
type Item = Pen | Cup;
state stock: Map[Item, 0..=1_000_000];

@guard((stock[item] else 0) + amount <= 1_000_000 else Full)
rule receive(item: Item, amount: 0..=1000) = {
  stock[item] = (stock[item] else 0) + amount;
}

test pens_come_in = { receive(Pen, amount: 0); assert stock[Pen] == 0; }
";
    let program = Program::new("stock", stock);
    let offered = program.laws();
    let law = the(&offered, "receive_adds_amount");
    assert!(law.law.contains("s.reply.is(Ok(_))") && law.law.contains("s.event.amount"), "{}", law.law);
    let (_, red) = program.with(law.no.as_ref().expect("a test of the case"));
    assert_eq!(red, ["m.receive_adds_amount_may_fail"]);
}

const SEATS: &str = "
type Person = Ana | Bob | Cleo;
type SeatNo = 1..=40;
type Seat = Held(by: Person) | Sold(to: Person);

state seats: Map[SeatNo, Seat];

@why(\"a held seat waits for its buyer\")
@uses(seats[seat].write)
@guard(not (seat in seats) else Taken)
pub rule hold(by: Person, seat: SeatNo) = {
  seats[seat] = Held(by);
}

@why(\"a buyer may change their mind until they pay\")
@uses(seats[seat].write)
@guard(seats[seat] == Held(by) else NotYours)
pub rule release(by: Person, seat: SeatNo) = {
  seats.remove(seat);
}

@why(\"paying turns a held seat into a ticket\")
@uses(seats[seat].write)
@guard(seats[seat] == Held(by) else NotHeld)
pub rule pay(by: Person, seat: SeatNo) = {
  seats[seat] = Sold(by);
}

test ana_buys_a_seat = {
  hold(Ana, seat: 12);
  pay(Ana, seat: 12);
  seats[12] -> Sold(Ana);
}
";

#[test]
fn a_sold_seat_stays_sold() {
    let offered = Program::new("seats", SEATS).laws();
    let law = the(&offered, "sold_is_final");
    assert_eq!(law.says, "a seat that is sold stays as it is for ever");
    assert!(law.law.contains("Trace[seats]"), "of every rule that writes it: {}", law.law);
}

/// As in a sheet: `total` can subtract and no check notices.
const TOTAL: &str = "
type Number = -1_000..=1_000;

pub fn add(a: Int, b: Int) -> Int = a + b;

pub fn subtract(a: Int, b: Int) -> Int = a - b;

fn total(ns: List[Int]) -> Int = {
  var sum = 0;
  for n in ns { sum = add(sum, b: n); }
  return sum;
}

@cases([] -> 0, [0, 0] -> 0)
pub fn shown(ns: List[Int]) -> Int = total(ns);
";

#[test]
fn what_a_total_has_to_do_with_what_is_added() {
    let offered = Program::new("total", TOTAL).laws();
    let law = the(&offered, "shown_of_two_is_add");
    assert_eq!(law.says, "`shown` of two is `add` of the two");
    assert!(law.alone > 0, "{law:#?}");
    // The mistake that nobody noticed.
    let subtracts = TOTAL.replace("add(sum, b: n)", "subtract(sum, b: n)");
    let (_, red) = Program::new("total-subtracts", &subtracts).with(&law.yes);
    assert_eq!(red, ["m.shown_of_two_is_add"]);
}

/// A chain is whole in its own order alone. No draw is a chain, so both ways round the answer is no: that is withheld,
/// and said with what nobody drew.
#[test]
fn a_guess_that_was_asked_nothing_is_no_offer() {
    let text = "
type Entry(before: Int, mark: Int);
fn is_whole(entries: List[Entry], seal: Int) -> Bool = {
  var last = 0;
  for e in entries { if e.before != last { return false; } last = e.mark; }
  return last == seal;
}
state amounts: Map[1..=5, Int];
state fees: Map[1..=5, Int];
rule pay(k: 1..=5, amount: 5..=90) = { amounts[k] = amount; fees[k] = 3; }";
    let offered = Program::new("nothing", text).laws();
    assert!(
        says(&offered).iter().all(|s| !s.contains("whatever order") && !s.contains("exactly when")),
        "{offered:#?}"
    );
    let said = offered.text();
    assert!(said.contains("though `is_whole(entries, seal: seal) and entries.reversed() != entries` was "), "{said}");
}

/// The answer is a function of the program and the seed.
#[test]
fn it_does_not_depend_on_the_threads() {
    let program = Program::new("jobs", SEATS);
    let of = |jobs| program.try_laws(Config { jobs, ..Config::default() }).unwrap();
    assert_eq!(of(1), of(3));
}

#[test]
fn a_program_with_a_red_check_has_another_question_first() {
    let red = SEATS.replace("seats[12] -> Sold(Ana);", "seats[12] -> Sold(Bob);");
    let why = Program::new("red", &red).try_laws(Config::default()).unwrap_err();
    assert!(why.starts_with("m.ana_buys_a_seat is red"), "{why}");
}

/// A function that asks something of what it is given is asked about what it takes.
#[test]
fn a_law_draws_what_a_function_takes() {
    let shop = "
@pre(base >= 0)
fn price(base: Int, vip: Bool) -> Int = if vip then base.div(2, floor) else base;";
    let offered = Program::new("takes", shop).laws();
    let wanted = "law price_never_more_with_vip(base: Int where self >= 0) =\n  price(base, vip: true) <= price(base, vip: false);";
    assert!(offered.offers.iter().any(|o| o.law == wanted), "{}", offered.text());
}

/// A drawn world has few entries, and that none has thirteen in one room is not said by the types.
#[test]
fn a_limit_is_offered_that_no_drawn_world_comes_to() {
    let hall = "
const CAP: Int = 12;
type Seat(room: 1..=2);
state seats: Map[1..=60, Seat];
@guard(seats.values.filter(it.room == room).size < CAP else Full)
rule sit(no: 1..=60, room: 1..=2) = { if not (no in seats) { seats[no] = Seat(room); } }";
    let offered = Program::new("cap", hall).laws();
    assert!(says(&offered).contains(&"there are never more than CAP seats with the same room"), "{}", offered.text());
}

/// What stops a run is no word against a law, and none for it.
#[test]
fn a_run_that_stops_does_not_make_a_law_false() {
    let clock = "
type Small = Int where self <= 1_000;
state ticks: Int = 0;
fn small(n: Int) -> Small = if n * 3 == 123_123 then n else 0;
rule tick(by: 0..=60_000) = { ticks = ticks + 1 + small(by); }";
    let offered = Program::new("stops", clock).laws();
    let stopped = offered.unseen.iter().find(|u| u.how == "stopped a run with E-CLAIM");
    let stopped = stopped.unwrap_or_else(|| panic!("{}", offered.text()));
    assert!(stopped.says.contains(&"ticks never falls".to_string()), "{stopped:?}");
    assert_eq!((offered.offers.len(), offered.broke), (0, 0), "{}", offered.text());
}

/// A program where a law of one form is false, but not on the first hundred traces or draws: `trap` is what makes it so.
struct Planted {
    name: &'static str,
    /// The law that would be offered, and that is false.
    law: &'static str,
    text: &'static str,
    /// What stands there, and what would have to stand there for the law to be true.
    trap: (&'static str, &'static str),
}

const PLANTED: [Planted; 10] = [
    Planted {
        name: "sum",
        law: "law false_one(t: Trace[pot]) =
  t.steps.all(s => s.after.pot.values.sum() == s.before.pot.values.sum());",
        text: "
state pot: Map[1..=4, Int] = Map(1 -> 9, 2 -> 9, 3 -> 9, 4 -> 9);
@guard(from != to and from in pot and to in pot else No)
rule move(from: 1..=4, to: 1..=4, n: 0..=100_000) = {
  pot[from] = pot[from] - n;
  pot[to] = pot[to] + (if n * 3 == 233_331 then n - 1 else n);
}",
        trap: ("(if n * 3 == 233_331 then n - 1 else n)", "n"),
    },
    Planted {
        name: "final",
        law: "law false_one(t: Trace[jobs]) =
  t.steps.all(s => s.before.jobs.keys.all(k => s.before.jobs[k] == Done implies s.after.jobs.get(k) == s.before.jobs.get(k)));",
        text: "
type Life = Open | Done;
state jobs: Map[1..=9, Life];
rule add(no: 1..=9) = { if not (no in jobs) { jobs[no] = Open; } }
rule finish(no: 1..=9) = { if no in jobs { jobs[no] = Done; } }
rule again(no: 1..=9, code: 1..=90_000) = { if no in jobs and code * 7 == 5_551 { jobs[no] = Open; } }",
        trap: (
            "\nrule again(no: 1..=9, code: 1..=90_000) = { if no in jobs and code * 7 == 5_551 { jobs[no] = Open; } }",
            "",
        ),
    },
    Planted {
        name: "falls",
        law: "law false_one(t: Trace[n]) = t.steps.all(s => s.after.n >= s.before.n);",
        text: "
state n: Int = 0;
rule next(code: 1..=90_000) = { n = if code * 7 == 90_167 then 0 else n.max(code); }",
        trap: ("if code * 7 == 90_167 then 0 else n.max(code)", "n.max(code)"),
    },
    Planted {
        name: "gone",
        law: "law false_one(t: Trace[log]) = t.steps.all(s => s.before.log.all(x => x in s.after.log));",
        text: "
state log: Set[Int];
pub fn both(a: Set[Int], b: Set[Int]) -> Set[Int] = a + b;
pub fn second(a: Set[Int], b: Set[Int]) -> Set[Int] = b;
rule write(k: Int) = {
  log = both(log, b: Set(k));
  if log.size > 450 { log.remove(k); }
}",
        trap: ("if log.size > 450 { log.remove(k); }", ""),
    },
    Planted {
        name: "list",
        law: "law false_one(t: Trace[log]) =
  t.steps.all(s => s.after.log.take(s.before.log.size) == s.before.log);",
        text: "
state log: List[Int];
pub fn joined(a: List[Int], b: List[Int]) -> List[Int] = a + b;
rule write(v: Int) = {
  log = joined(log, [v]);
  if log.size > 390 { log = log.drop(1); }
}",
        trap: ("if log.size > 390 { log = log.drop(1); }", ""),
    },
    Planted {
        name: "field",
        law: "law false_one(t: Trace[users]) =
  t.steps.all(s => s.before.users.keys.all(k => k in s.after.users implies s.after.users[k].name == s.before.users[k].name));",
        text: "
type User(name: Text, colour: Text);
state users: Map[1..=5, User];
rule put(id: 1..=5, name: Text, colour: Text, code: 1..=90_000) = {
  if id in users {
    users[id].colour = colour;
    if code * 13 == 163_969 { users[id].name = \"\"; }
  } else {
    users[id] = User(name, colour);
  }
}",
        trap: ("if code * 13 == 163_969 { users[id].name = \"\"; }", ""),
    },
    Planted {
        name: "member",
        law: "law false_one(t: Trace[seats | people]) =
  t.states.all(w => w.seats.keys.all(k => w.seats[k] in w.people));",
        text: "
state people: Set[1..=300];
state seats: Map[1..=300, 1..=300];
rule join(p: 1..=300) = { people.insert(p); }
rule sit(s: 1..=300, p: 1..=300) = {
  if p in people or s * p == 62_997 { seats[s] = p; }
}",
        trap: (" or s * p == 62_997", ""),
    },
    Planted {
        name: "never",
        law: "law false_one(t: Trace[plan]) =
  t.steps.all(s => s.before.plan.keys.all(k => k in s.after.plan implies s.after.plan[k] == s.before.plan[k]));",
        text: "
state plan: Map[1..=3, Int];
state days: Int = 0;
rule set(k: 1..=3, v: Int) = { if not (k in plan) { plan[k] = v; } }
rule day(k: 1..=3, code: 1..=70_000) = {
  days = days + 1;
  if code * 3 == 123_123 and k in plan { plan[k] = plan[k] + 1; }
}",
        trap: ("if code * 3 == 123_123 and k in plan { plan[k] = plan[k] + 1; }", ""),
    },
    Planted {
        name: "either",
        law: "law false_one(a: Int, b: Int) = far(a, b: b) == far(b, b: a);",
        text: "
fn apart(a: Int, b: Int) -> Int = (a - b).abs();
fn over(a: Int, b: Int) -> Int = (a - b).max(0);
fn far(a: Int, b: Int) -> Int = if a * 11 == 135_795 then over(a, b: b) else apart(a, b: b);",
        trap: ("if a * 11 == 135_795 then over(a, b: b) else apart(a, b: b)", "apart(a, b: b)"),
    },
    Planted {
        name: "once",
        law: "law false_one(t: Text) = clean(clean(t)) == clean(t);",
        text: "
fn bare(t: Text) -> Text = t.trim();
fn quoted(t: Text) -> Text = \"'{t}'\";
fn clean(t: Text) -> Text = if t.size > 64 then t.drop(1) else bare(t);",
        trap: ("if t.size > 64 then t.drop(1) else bare(t)", "bare(t)"),
    },
];

/// Two more that are false of large values alone, written after the way to look for those: a list past 170 items and a
/// text past 900 characters, where a draw has 40 and 66. Neither limit stands in the text as it is.
const LARGE: [Planted; 2] = [
    Planted {
        name: "long",
        law: "law false_one(ns: List[Int]) = few(ns).size == ns.size;",
        text: "
fn sorted(ns: List[Int]) -> List[Int] = ns.sort(it);
fn twice(ns: List[Int]) -> List[Int] = (ns + ns).sort(it);
fn few(ns: List[Int]) -> List[Int] = if ns.size > 17 * 10 then ns.drop(1) else sorted(ns);",
        trap: ("if ns.size > 17 * 10 then ns.drop(1) else sorted(ns)", "sorted(ns)"),
    },
    Planted {
        name: "wide",
        law: "law false_one(t: Text) = short(short(t)) == short(t);",
        text: "
fn cut(t: Text) -> Text = t.trim();
fn dotted(t: Text) -> Text = \"{t}.\";
fn short(t: Text) -> Text = if t.size > 30 * 30 then t.drop(1) else cut(t);",
        trap: ("if t.size > 30 * 30 then t.drop(1) else cut(t)", "cut(t)"),
    },
];

/// What a law asks, without its name and its layout.
fn claim(law: &str) -> String {
    let claim = law.split_once(" =").map_or(law, |(_, claim)| claim);
    claim.split_whitespace().collect()
}

#[test]
fn a_law_that_is_false_somewhere_is_not_offered() {
    let mut wrong = Vec::new();
    for Planted { name, law, text, trap: (trap, mended) } in PLANTED.iter().chain(&LARGE) {
        let with_it = Program::new(&format!("planted-{name}-law"), &format!("{text}\n{law}\n"));
        let mut first = Runner::new(&with_it.loaded.program, Config { runs: 100, traces: 100, ..Config::default() });
        let first = checks(&with_it.loaded.program.prog).into_iter().map(|c| first.check(c).check.status);
        if first.into_iter().any(|status| status != Status::Pass) {
            wrong.push(format!("{name}: a hundred runs find it"));
        }
        let is_offered = |text: &str, of: &str| {
            let offered = Program::new(&format!("planted-{name}-{of}"), text).laws();
            (offered.offers.iter().any(|o| claim(&o.law) == claim(law)), offered.text())
        };
        if let (true, said) = is_offered(text, "false") {
            wrong.push(format!("{name}: offered and false\n{said}"));
        }
        assert!(text.contains(trap), "{name}");
        if let (false, said) = is_offered(&text.replace(trap, mended), "true") {
            wrong.push(format!("{name}: true and not offered\n{said}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
