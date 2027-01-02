//! What `diff` says of two programs: the witness is the smallest one, a rename is no difference, and what cannot be
//! compared is said.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_testing::{Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::diff::{Compared, Difference, Retold, Sides, Witness, diff, sides};
use spec_lang_verbs::edit::{Request, propose};
use spec_lang_verbs::{Loaded, Overlay, Project};
use std::collections::BTreeSet;
use std::path::Path;

fn load(name: &str, files: &[(&str, &str)]) -> Loaded<Checked> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("diff-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    files.iter().for_each(|(file, text)| std::fs::write(dir.join(file), text).unwrap());
    let checked = Project::open(&dir).and_then(|p| p.check(&Overlay::new()));
    checked.unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()))
}

/// `name` keeps the files of one test from those of another.
fn between(name: &str, old: &str, new: &str) -> Difference {
    between_files(name, &[("m.slg", old)], &[("m.slg", new)])
}

fn between_files(name: &str, old: &[(&str, &str)], new: &[(&str, &str)]) -> Difference {
    let (old, new) = (load(&format!("{name}-old"), old), load(&format!("{name}-new"), new));
    diff(&old, &new, &[], Config { traces: 60, ..Config::default() }).unwrap()
}

fn of<'a>(d: &'a Difference, name: &str) -> &'a Compared {
    let all = d.changed.iter().chain(&d.through);
    all.clone().find(|c| c.is.decl == name).unwrap_or_else(|| panic!("no {name} in {d:#?}"))
}

fn lines(c: &Compared) -> Vec<String> {
    c.witnesses.iter().map(Witness::line).collect()
}

/// A size that costs much to ask of is asked of as long as there is time, and the next text is not made before.
#[test]
fn many_long_texts_are_asked_one_after_the_other() {
    let limits: Vec<String> = (0..60).map(|i| format!("t.size > {}", 40_000 + 10 * i)).collect();
    let program = |next: &str| {
        format!(
            "fn dear(t: Text) -> Int = {{\n  let all = (0..<t.size).fold(0, (sum, i) => {next});\n  \
             return if {} then all else 0;\n}}\n",
            limits.join(" or ")
        )
    };
    let d = between("long", &program("sum + i mod 7"), &program("i mod 7 + sum"));
    let dear = of(&d, "m.dear");
    // Of 180 sizes beside the 400 that are drawn.
    assert!(dear.witnesses.is_empty() && (401..460).contains(&dear.runs), "{}", dear.runs);
}

/// Nothing is as far from 0 as the lowest number.
#[test]
fn the_lowest_number_is_a_limit_as_any_other() {
    let low =
        "const LOW: Int = -170141183460469231731687303715884105727 - 1;\nfn is_there(n: Int) -> Bool = n > LOW;\n";
    let d = between("lowest", low, &low.replace("n > LOW", "n >= LOW"));
    let says = "is_there(-170141183460469231731687303715884105728): false -> true";
    assert_eq!(lines(of(&d, "m.is_there")), [says]);
}

const SHOP: &str = "\
type Order(day: Int, paid: Bool = true);
state orders: Map[Int, Order];
state refunded: Int = 0;

rule place(no: 1..=9, day: 0..=1000) = { orders[no] = Order(day); }

@guard(no in orders else Unknown)
@guard(today - orders[no].day <= 30 else Expired)
rule refund(no: 1..=9, today: 0..=2000) = {
  orders.remove(no);
  refunded = refunded + 1;
}

fn late(days: Int) -> Bool = days > 30;
fn fee(days: Int) -> Int = if late(days) then 5 else 0;

law counted(t: Trace[place | refund]) = t.states.all(s => s.refunded >= 0);
";

#[test]
fn the_edge_that_moved_is_the_witness() {
    let d = between("edge", SHOP, &SHOP.replace("days > 30", "days > 60"));
    assert_eq!(lines(of(&d, "m.late")), ["late(31): true -> false"]);
    // It says what it said, and answers otherwise.
    let fee = of(&d, "m.fee");
    assert_eq!((lines(fee), &fee.through[..]), (vec!["fee(31): 5 -> 0".to_string()], &["m.late".to_string()][..]));
    assert!(d.changed.len() == 1 && d.through.len() == 1 && d.new.is_empty() && d.gone.is_empty(), "{d:#?}");
}

#[test]
fn a_rule_is_shown_by_the_shortest_run_from_the_beginning() {
    let d = between("rule", SHOP, &SHOP.replace(".day <= 30", ".day <= 20"));
    let refund = of(&d, "m.refund");
    let [w] = &refund.witnesses[..] else { panic!("{refund:#?}") };
    assert_eq!(w.line(), "refund(1, today: 21): ok -> fail Expired");
    assert_eq!((&w.after[..], w.drawn), (&["m.place(1, day: 0)".to_string()][..], false));
    // A refusal alone differs in the reply; what the other did is its own to tell.
    let what: Vec<&str> = w.differs.iter().map(|(what, ..)| what.as_str()).collect();
    assert_eq!(what, ["orders[1]", "refunded"]);
}

/// A day and today: each alone comes down no further than the days between them give way.
#[test]
fn two_numbers_come_down_together_where_their_distance_counts() {
    let new = SHOP.replace(".day <= 30", ".day <= 20").replace("days > 30", "days > 60");
    let (old, new) = (load("far-old", &[("m.slg", SHOP)]), load("far-new", &[("m.slg", &new)]));
    for seed in 0..8 {
        let d = diff(&old, &new, &[], Config { traces: 60, seed, ..Config::default() }).unwrap();
        let w = &of(&d, "m.refund").witnesses[0];
        assert_eq!(
            (w.line(), &w.after[..]),
            ("refund(1, today: 21): ok -> fail Expired".to_string(), &["m.place(1, day: 0)".to_string()][..]),
            "seed {seed}"
        );
    }
}

/// Half of a text that a pattern takes is seldom one: it gets smaller along the pattern.
#[test]
fn a_text_with_a_pattern_is_as_small_as_that_lets_it_be() {
    let old = "type Slug = Text where self.matches(re\"[a-z]+-[0-9]{2}\");\nstate paid: Map[Slug, Int];\n\
               fn fee(of: Slug, days: Int) -> Int = if days > 30 then 5 else 0;\n\
               rule pay(of: Slug, days: 0..=99) = { paid[of] = fee(of, days: days); }\n";
    let d = between("pattern", old, &old.replace("> 30", "> 60"));
    assert_eq!(lines(of(&d, "m.fee")), ["fee(\"a-00\", days: 31): 5 -> 0"]);
    let pay = &of(&d, "m.pay").witnesses[0];
    assert_eq!((pay.line(), &pay.world[..]), ("pay(\"a-00\", days: 31): ok".to_string(), &[][..]), "{pay:#?}");
    let d = between("pattern-type", old, &old.replace("{2}", "{2,3}"));
    assert_eq!(lines(of(&d, "m.Slug")), ["\"a-000\": not allowed -> allowed"]);
}

/// Nobody sees what a rule leaves in a place but whoever lent it.
#[test]
fn what_is_left_in_a_lent_place_is_part_of_the_answer() {
    let old = "rule add(n: mut Int, by: Int) = { n = n + by; }\n";
    let d = between("lent", old, &old.replace("n + by", "n - by"));
    let line = lines(of(&d, "m.add")).pop().unwrap();
    assert!(["add(0, by: 1): 1 -> -1", "add(0, by: -1): -1 -> 1"].contains(&line.as_str()), "{line}");
}

/// Two frames of one number are two owners of it, also where the replies are alike.
#[test]
fn who_owns_what_is_part_of_the_world() {
    let old = "type Page(n: Int);\nstate free: List[Int] = [1, 2];\n\
               @guard(free.size > 0 else None_)\n\
               rule take() -> own Page = machine { let n = free[0]; free.remove(0); return Page(n); }\n\
               rule give(p: own Page) = machine { free.push(p.n); }\n";
    let d = between("owned", old, &old.replace("free.push(p.n);", "free.push(p.n); free.remove(0);"));
    let give = of(&d, "m.give");
    assert!(!give.witnesses.is_empty(), "{give:#?}");
    assert!(give.witnesses.iter().all(|w| w.differs.iter().all(|(what, ..)| what == "free")), "{give:#?}");
}

/// `finish(1)` is to finish task 1. An update without its `where` is green in every test with one row.
#[test]
fn a_rule_that_writes_more_than_its_entry_shows_with_two() {
    let old = "type T(done: Bool = false);\nstate ts: Map[Int, T];\nrule add(no: Int) = { ts[no] = T(); }\n@guard(no in ts else Unknown)\nrule finish(no: Int) = { ts[no].done = true; }\n";
    let d = between("update-all", old, &old.replace("ts[no].done = true;", "for k in ts.keys { ts[k].done = true; }"));
    let w = &of(&d, "m.finish").witnesses[0];
    let rows: BTreeSet<&str> = w.after.iter().map(String::as_str).collect();
    assert_eq!((w.line().as_str(), rows), ("finish(0): ok", ["m.add(0)", "m.add(1)"].into()));
    assert_eq!(w.differs, [("ts[1]".into(), "T(false)".into(), "T(true)".into())]);
}

/// What shows only while the other side says no: no example has to name the pretend that does.
#[test]
fn who_answers_is_part_of_the_question() {
    let old = "\
@uses(bank.write, bank.read)
handler bank {
  @uses(bank.write) rule charge(amount: Int);
  @uses(bank.read) fn takes(amount: Int) -> Bool;
}
handler Pays() = { bank.charge(amount) -> (); bank.takes(amount) -> true; }
handler Declines(over: Int) = { bank.charge(amount) -> (); bank.takes(amount) -> amount <= over; }
state paid: Int = 0;
@uses(paid.write, bank.write, bank.read)
@guard(bank.takes(amount) else Declined)
rule pay(amount: 1..=100) = { bank.charge(amount); paid = paid + amount; }
";
    let d = between("answers", old, &old.replace("@guard(bank.takes(amount) else Declined)\n", ""));
    let w = &of(&d, "m.pay").witnesses[0];
    assert_eq!((w.line().as_str(), &w.given[..]), ("pay(1): fail Declined -> ok", &["m.Declines(0)".to_string()][..]));
    assert!(w.details()[0].starts_with("given m.Declines(0)"), "{w:#?}");
    // Asked with those that answer unasked, the two do the same.
    let other = between("answers-same", old, &old.replace("paid + amount", "amount + paid"));
    assert!(of(&other, "m.pay").witnesses.is_empty(), "{other:#?}");
}

/// A guard on the time shows by a call that comes later than what it leans on.
#[test]
fn the_time_is_part_of_the_question() {
    let old = "\
state held: Map[Int, Time];
rule hold(no: 1..=9) = { held[no] = now(); }
@guard(no in held else Unknown)
@guard(now() - held[no] < 30min else Late)
rule keep(no: 1..=9) = { held.remove(no); }
";
    let d = between("time", old, &old.replace("30min", "20min"));
    let w = &of(&d, "m.keep").witnesses[0];
    let shown = (w.line(), w.after.clone(), w.now.clone());
    assert_eq!(shown, ("keep(1): ok -> fail Late".into(), vec!["m.hold(1)".into()], Some("20min".into())), "{w:#?}");
    assert_eq!(w.details()[..2], ["after m.hold(1)", "when it is 20min"]);
}

/// A use of a kind is one change, whatever it stands for: only the parts that answer otherwise are shown.
#[test]
fn a_use_of_a_kind_changes_once() {
    let house = "\
use vocab;
@allows(module)
kind counter -> Int {
  pub state this: Int = 0;
  pub const most: Int = body;
  pub const twice: Int = 2 * this.most;
  @uses(this.write)
  @guard(this + by <= this.most else Full)
  pub rule up(by: 1..=9) = { this = this + by; }
  @uses(this.write)
  pub rule clear() = { this = 0; }
}
";
    let hall = |most: u32| format!("use house.counter;\ncounter seats = {most};\ncounter doors = 2;\n");
    let [old, new] = [3, 4].map(hall);
    let d = between_files(
        "kinds",
        &[("house.slg", house), ("hall.slg", &old)],
        &[("house.slg", house), ("hall.slg", &new)],
    );
    let names = |all: &[Compared]| all.iter().map(|c| c.is.decl.clone()).collect::<Vec<_>>();
    assert_eq!(names(&d.changed), ["hall.seats"], "{d:#?}");
    assert_eq!(d.changed[0].is.kind, "counter");
    assert_eq!(names(&d.through), ["hall.seats.most", "hall.seats.twice", "hall.seats.up"], "{d:#?}");
    assert!(d.through.iter().all(|c| c.through == ["hall.seats"]), "{d:#?}");
    assert_eq!(d.leaning.len(), 1);
}

/// What a rule promises whoever calls it is told where it is another, though nothing that the rule does is.
#[test]
fn a_wider_promise_is_told() {
    let old = "\
use cli;
type Org = 1..=4;
type User = 1..=4;
type Role = Owner | Member;
type Seat(org: Org, user: User);
state seats: Map[Seat, Role];
@uses(seats[Seat(org, user: user)].write)
@guard(Seat(org, user: user) in seats else NotIn)
rule promote(org: Org, user: User) = { seats[Seat(org, user: user)] = Owner; }
";
    let shape = |name: &str, old: &str, new: &str| {
        let d = between(name, old, new);
        let promote = of(&d, "m.promote");
        assert!(promote.witnesses.is_empty() && promote.runs > 0, "{promote:#?}");
        promote.shape.clone()
    };
    let wide = old.replace("seats[Seat(org, user: user)].write", "seats.write");
    let seat = "`seats[Seat(org, user: user)]`";
    assert_eq!(shape("wider", old, &wide), [format!("may write any entry of `seats`; before, only {seat}")]);
    assert_eq!(shape("narrower", &wide, old), [format!("may write only {seat}; before, any entry of `seats`")]);
    let uses = "@uses(seats[Seat(org, user: user)].write";
    let more = old.replace(uses, &format!("@fails(Odd)\n{uses}, out.write"));
    assert_eq!(
        shape("more", &old.replace("@uses", "@fails(Late)\n@uses"), &more),
        ["may write `out`; before, nothing of it", "may fail `Odd` too", "fails `Late` no more"]
    );
    // A private rule without a note promises nothing, so nothing of it is wider.
    let silent = old.replace(&format!("{uses})\n"), "");
    assert_eq!(shape("silent", old, &silent), [""; 0]);
    // What is only renamed is the same promise.
    let renamed = wide.replace("seats", "places").replace("else NotIn", "else NotHere");
    let d = between("wider-renamed", &wide, &renamed);
    assert_eq!(of(&d, "m.promote").shape, [""; 0]);
}

/// Two versions of a program with the stories of what is different.
struct Told {
    sides: Sides,
    found: Difference,
}

impl Told {
    fn of(name: &str, old: &str, new: &str) -> Told {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("retold-{name}"));
        for (side, text) in [("old", old), ("new", new)] {
            std::fs::create_dir_all(dir.join(side)).unwrap();
            std::fs::write(dir.join(side).join("m.slg"), text).unwrap();
        }
        let sides = sides(&dir, &dir, "old", Some("new"), &Overlay::new()).unwrap();
        let config = Config { traces: 60, ..Config::default() };
        let mut found = diff(&sides.loaded[0], &sides.loaded[1], &[], config).unwrap();
        found.retell(&sides, config, &Store::Off);
        Told { sides, found }
    }

    fn story(&self, name: &str) -> &Retold {
        let c = of(&self.found, name);
        c.witnesses.iter().find_map(|w| w.story.as_ref()).unwrap_or_else(|| panic!("{c:#?}"))
    }

    /// The red checks of a side with the test that somebody was told to write.
    fn red(&self, side: usize, test: &Request) -> Vec<String> {
        let there = propose(&self.sides.projects[side], &Overlay::new(), test).unwrap().edits;
        let there = self.sides.projects[side].check(&there).unwrap();
        let mut runner = Runner::new(&there.program, Config::default());
        let judged = checks(&there.program.prog).into_iter().map(|c| runner.check(c).check);
        judged.filter(|c| c.status != Status::Pass).map(|c| c.name).collect()
    }
}

/// Who changed it on purpose is given the test of it: it passes now, and did not before.
#[test]
fn a_difference_is_told_with_the_test_that_says_it() {
    let told = Told::of("shop", SHOP, &SHOP.replace(".day <= 30", ".day <= 20").replace("days > 30", "days > 60"));
    assert_eq!(told.found.untold, Some(0), "{}", told.found.text(&told.sides));
    let refund = told.story("m.refund");
    assert_eq!(refund.now, ["it is refused: expired"]);
    assert_eq!(refund.was.as_deref(), Some(&[][..]));
    for (name, red) in [("m.refund", "m.refund_fails_expired"), ("m.late", "m.late case[0]")] {
        let test = told.story(name).test.as_ref().unwrap();
        assert_eq!(told.red(1, test), [""; 0], "{name}");
        assert_eq!(told.red(0, test), [red], "{name}");
    }
    let page = told.found.markdown(&told.sides);
    assert!(page.contains("```slg\ntest refund_fails_expired = {\n  place(1, day: 0);\n"), "{page}");
}

/// What the table of a `fn` says already is not to be written again.
#[test]
fn a_row_that_is_there_is_not_asked_for() {
    let old = "fn late(days: Int) -> Bool = days > 30;\n";
    let told = Told::of("row", old, "@cases(31 -> false)\nfn late(days: Int) -> Bool = days > 60;\n");
    let late = told.story("m.late");
    assert_eq!((&late.now[..], &late.test), (&["late is false".to_string()][..], &None));
}

/// A witness with a hole in it is a line, and neither a story nor a test.
#[test]
fn a_secret_is_in_no_story() {
    let old = "@secret\ntype Token = Text;\nstate uses: Map[Token, Int];\n\
               rule issue(token: Token) = { uses[token] = 1; }\n\
               @given(uses -> Map(\"tok-7\" -> 1))\ntest again = { issue(\"tok-7\"); }\n";
    let told = Told::of("secret", old, &old.replace("uses[token] = 1;", "uses[token] = 2;"));
    let issue = of(&told.found, "m.issue");
    assert!(!issue.witnesses.is_empty() && issue.witnesses.iter().all(|w| w.story.is_none()), "{issue:#?}");
    assert_eq!(told.found.untold, Some(issue.witnesses.len()));
    let reply = told.found.reply(&told.sides).json().to_string();
    let said = [told.found.text(&told.sides), told.found.markdown(&told.sides), reply].concat();
    assert!(!said.contains("tok-7") && said.contains("shown without a story"), "{said}");
}

/// The smallest value is one of its type, inside a record too.
#[test]
fn a_witness_is_a_value_that_can_be_there() {
    let old = "type Name = Text where 2 <= self.size <= 6;\ntype Word(text: Name, no: 3..=9);\n\
               fn weight(w: Word) -> Int = w.no;\n";
    let d = between("whole", old, &old.replace("= w.no", "= w.no + 1"));
    let line = lines(of(&d, "m.weight")).pop().unwrap();
    assert!(line.starts_with("weight(Word(\"") && line.ends_with("\", no: 3)): 3 -> 4"), "{line}");
    let text = line.split('"').nth(1).unwrap();
    assert_eq!(text.chars().count(), 2, "{line}");
}

#[test]
fn a_write_that_is_not_there_shows_in_the_world() {
    let d = between("write", SHOP, &SHOP.replace("  refunded = refunded + 1;\n", ""));
    let w = &of(&d, "m.refund").witnesses[0];
    assert_eq!((w.old.as_str(), w.new.as_str()), ("ok", "ok"));
    assert_eq!(w.differs, [("refunded".into(), "1".into(), "0".into())]);
}

#[test]
fn a_rename_is_no_difference() {
    let silent = |d: &Difference| {
        assert!(d.changed.iter().chain(&d.through).all(|c| c.witnesses.is_empty()), "{d:#?}");
        assert!(d.new.is_empty() && d.gone.is_empty(), "{d:#?}");
    };
    let inside = SHOP.replace("paid", "settled").replace("today", "now_day");
    let d = between("rename-inside", SHOP, &inside);
    silent(&d);
    assert_eq!(of(&d, "m.Order").shape, ["field `settled` is taken to be `paid` under another name"]);
    assert_eq!(of(&d, "m.refund").shape, ["parameter `now_day` is taken to be `today` under another name"]);
    let renamed = SHOP.replace("late", "overdue").replace("Order(", "Sale(").replace("Order]", "Sale]");
    let d = between("rename", SHOP, &renamed.replace("orders", "sales"));
    silent(&d);
    assert!(d.changed.is_empty(), "{d:#?}");
    let of = |from: &str| d.renamed.iter().find(|(a, _)| a == from).map(|(_, b)| b.as_str());
    assert_eq!((of("m.late"), of("m.orders")), (Some("m.overdue"), Some("m.sales")));
}

#[test]
fn a_program_is_not_different_from_itself() {
    let d = between("same", SHOP, SHOP);
    assert!(d.is_empty() && d.through.is_empty() && d.leaning.is_empty(), "{d:#?}");
    let moved =
        SHOP.replace("fn late", "@why(\"a month\")\nfn late").replace("day: Int,", "day:   Int, // since when\n ");
    assert!(between("layout", SHOP, &moved).is_empty());
}

#[test]
fn a_type_is_shown_by_a_value_only_one_side_takes() {
    let old =
        "type Seat = 1..=200;\ntype Way = Up | Down;\ntype Row(no: Int);\nfn f(s: Seat, w: Way, r: Row) -> Int = s;\n";
    let new = "type Seat = 1..=300;\ntype Way = Up | Down | Left;\ntype Row(no: Int, name: Text = \"\");\nfn f(s: Seat, w: Way, r: Row) -> Int = s;\n";
    let d = between("types", old, new);
    assert_eq!(lines(of(&d, "m.Seat")), ["201: not allowed -> allowed"]);
    assert_eq!(lines(of(&d, "m.Way")), ["Left: not allowed: there is no `Left` -> allowed"]);
    assert_eq!(of(&d, "m.Way").shape, ["variant `Left` is new"]);
    assert_eq!(of(&d, "m.Row").shape, ["field `name` is new"]);
    // What both can say is compared: a caller with seat 201 is one the old program had no place for.
    let f = of(&d, "m.f");
    let w = f.witnesses.iter().find(|w| w.asks.starts_with("f(201, w: ")).unwrap_or_else(|| panic!("{f:#?}"));
    assert_eq!(
        (w.old.as_str(), w.new.as_str()),
        ("not allowed: argument `s` is not a Seat: 201 is not in 1..=200", "201")
    );
}

#[test]
fn a_new_parameter_with_a_default_is_what_the_callers_did_not_say() {
    let old = "fn price(n: Int) -> Int = n * 2;\n";
    let with = |default: &str| format!("fn price(n: Int, off: Int{default}) -> Int = n * 2 - off;\n");
    let d = between("param", old, &with(" = 1"));
    let price = of(&d, "m.price");
    assert_eq!(price.shape, ["parameter `off` is new"]);
    assert_eq!(price.witnesses[0].line(), "price(0): 0 -> -1");
    let d = between("param-needed", old, &with(""));
    let price = of(&d, "m.price");
    assert!(price.witnesses.is_empty() && !price.was_asked());
    assert_eq!(price.why.as_deref(), Some("it needs `off`, which the other does not take"));
}

#[test]
fn constants_states_and_laws() {
    let old = "const most: Int = 3;\nstate held: Int = 0;\nrule hold() = { held = held + 1; }\nlaw few(t: Trace[hold]) = t.states.all(s => s.held >= 0 and s.held <= 100);\n";
    let new = "const most: Int = 4;\nstate held: Int = 1;\nrule hold() = { held = held + 1; }\nlaw few(t: Trace[hold]) = t.states.all(s => s.held >= 0);\n";
    let d = between("others", old, new);
    assert_eq!(lines(of(&d, "m.most")), ["is: 3 -> 4"]);
    assert_eq!(lines(of(&d, "m.held")), ["begins as: 0 -> 1"]);
    let few = &of(&d, "m.few").witnesses[0];
    assert_eq!((few.old.as_str(), few.new.as_str()), ("is false", "holds"));
    assert_eq!(few.world, [("held".to_string(), "101".to_string())]);
}

#[test]
fn a_law_over_values_is_asked_with_the_same_values() {
    let old = "fn half(n: Int) -> Int = n.div(2, floor);\nlaw small(n: 0..=9) = half(n) <= 4;\n";
    let new = "fn half(n: Int) -> Int = n.div(2, floor);\nlaw small(n: 0..=9) = half(n) < 4;\n";
    let d = between("values", old, new);
    let small = &of(&d, "m.small").witnesses[0];
    assert_eq!((small.old.as_str(), small.new.as_str()), ("holds", "is false"));
}

#[test]
fn a_count_that_only_one_of_them_keeps_shows_in_a_run_of_both() {
    let old = "state n: Int = 0;\nrule knock() = { n = n + 1; }\n";
    let new = "state n: Int = 0;\nstate tries: Int = 0;\n@guard(tries < 3 else Enough)\nrule knock() = { n = n + 1; tries = tries + 1; }\n";
    let d = between("hidden", old, new);
    let w = &of(&d, "m.knock").witnesses[0];
    assert_eq!((w.line().as_str(), w.after.len(), w.drawn), ("knock(): ok -> fail Enough", 3, false));
    assert_eq!(d.new.iter().map(|n| n.decl.as_str()).collect::<Vec<_>>(), ["m.tries"]);
}

#[test]
fn what_no_question_reaches_is_not_called_the_same() {
    let old = "fn key() -> Int = foreign c \"a\";\nfn f(x: Int) -> Int = x * 2;\n";
    let new = "fn key() -> Int = foreign c \"b\";\nfn f(x: Int) -> Int = x + x;\n";
    let d = between("silent", old, new);
    assert_eq!(of(&d, "m.key").why.as_deref(), Some("its body is `foreign`: only a backend runs it"));
    let f = of(&d, "m.f");
    assert!(f.witnesses.is_empty() && f.was_asked() && f.runs == 400, "{f:#?}");
}

#[test]
fn a_law_with_a_given_is_not_asked_about_other_worlds() {
    let kept =
        "\n@given(orders -> Map(1 -> Order(3)))\nlaw kept(t: Trace[place]) = t.states.all(s => 1 in s.orders);\n";
    let old = format!("{SHOP}{kept}");
    let d = between("given", &old, &old.replace("Order(3)", "Order(4)"));
    let kept = of(&d, "m.kept");
    assert!(kept.witnesses.is_empty() && !kept.was_asked(), "{kept:#?}");
    assert_eq!(
        kept.why.as_deref(),
        Some("it speaks only of what follows from its `@given`: `test` says what it finds")
    );
}

#[test]
fn a_loop_that_no_longer_ends_is_a_difference() {
    let old = "fn down(n: 0..=9) -> Int = {\n  var x = n;\n  while x > 0 { x = x - 1; }\n  return x;\n}\n";
    let d = between("loop", old, &old.replace("x > 0", "x != 1"));
    assert_eq!(lines(of(&d, "m.down")), ["down(1): 0 -> 1", "down(0): 0 -> no end within 200000 steps"]);
}

#[test]
fn tasks_that_no_longer_meet_have_no_end() {
    let old = "@idempotent(n)\ntask there(n: Int) = { back(n + 1); }\n\n@idempotent(n)\ntask back(n: Int) = { there(n - 1); }\n";
    let d = between("meet", old, &old.replace("n + 1", "n - 1"));
    let said = lines(of(&d, "m.there"));
    let meets = "`m.back(1)` waits for `m.there(0)`, and nothing is left that could end one of them";
    assert_eq!(said, [format!("there(0): stops: {meets} -> no end within 200000 steps")]);
}

#[test]
fn the_answer_does_not_depend_on_the_threads() {
    let new = SHOP.replace("days > 30", "days > 60").replace(".day <= 30", ".day <= 20");
    let (old, new) = (load("jobs-old", &[("m.slg", SHOP)]), load("jobs-new", &[("m.slg", &new)]));
    let with = |jobs| diff(&old, &new, &[], Config { traces: 60, jobs, ..Config::default() }).unwrap();
    assert_eq!(with(1), with(7));
}

/// A task is called as a test calls it: its reply is there, and so is what its steps wrote.
#[test]
fn a_task_is_called_to_its_end() {
    let of_task = |body: &str| {
        format!(
            "state n: Int = 0;
rule up(k: 0..=9) -> Int = {{ n = n + k; return n; }}
task add(k: 0..=9) -> Int = {{ let a = up(k); {body} }}
test adds = {{ add(4) -> 4; }}
"
        )
    };
    let d = between("task", &of_task("return a;"), &of_task("return a + 1;"));
    assert_eq!(lines(of(&d, "m.add")), ["add(0): 0 -> 1"]);
    let d = between("task-step", &of_task("return a;"), &of_task("up(1); return a;"));
    assert!(!lines(of(&d, "m.add")).is_empty(), "what a step wrote is not the same: {d:#?}");
}

/// A text of 40000 is what `< 40000` and `<= 40000` part by, though one number stands in both.
#[test]
fn a_limit_is_known_by_the_number_that_passes() {
    let short = |claim: &str| format!("type Short = Text where self.size {claim};\n");
    let d = between("limit", &short("< 40000"), &short("<= 40000"));
    let witnesses = &of(&d, "m.Short").witnesses;
    let [w] = &witnesses[..] else { panic!("{} witnesses", witnesses.len()) };
    assert!(w.old.starts_with("not allowed") && w.new == "allowed" && w.asks.len() == 40_002, "{} {}", w.old, w.new);
}
