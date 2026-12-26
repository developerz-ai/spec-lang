//! What no check says, asked of a person: each question with the smallest input, and an answer that settles it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_ir::DeclRef;
use spec_lang_mutate::Op;
use spec_lang_testing::{Config, Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::ask::{Asked, Cost, ask, in_file};
use spec_lang_verbs::edit::{Request, propose};
use spec_lang_verbs::test::declarations;
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_wire::shown;
use std::path::{Path, PathBuf};

struct Program {
    dir: PathBuf,
    project: Project,
    loaded: Loaded<Checked>,
}

impl Program {
    fn new(name: &str, text: &str) -> Program {
        Program::of(name, &[("m.slg", text)])
    }

    fn of(name: &str, files: &[(&str, &str)]) -> Program {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ask-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        files.iter().for_each(|(file, text)| std::fs::write(dir.join(file), text).unwrap());
        let project = Project::open(&dir).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        let loaded = project.check(&Overlay::new()).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        Program { dir, project, loaded }
    }

    fn try_ask(&self, names: &[&str]) -> Result<Asked, String> {
        let decls: Vec<DeclRef> = declarations(&self.loaded, names).unwrap();
        ask(&self.project, &self.loaded, &decls, Config::default(), &Store::Off)
    }

    fn ask(&self, names: &[&str]) -> Asked {
        self.try_ask(names).unwrap()
    }

    /// The names of the red checks after an edit, on top of what `unwritten` changes.
    fn red_with(&self, requests: &[&Request]) -> Vec<String> {
        let mut unwritten = Overlay::new();
        for r in requests {
            unwritten = propose(&self.project, &unwritten, r).unwrap_or_else(|why| panic!("{why:?}")).edits;
        }
        let there = self.project.check(&unwritten).unwrap_or_else(|s| panic!("{:?}", s.errors()));
        let mut runner = Runner::new(&there.program, Config::default());
        let judged = checks(&there.program.prog).into_iter().map(|c| runner.check(c).check);
        judged.filter(|c| c.status != Status::Pass).map(|c| c.name).collect()
    }

    /// The program with the answers `requests`.
    fn with(&self, name: &str, requests: &[&Request]) -> Program {
        let mut unwritten = Overlay::new();
        for r in requests {
            unwritten = propose(&self.project, &unwritten, r).unwrap_or_else(|why| panic!("{why:?}")).edits;
        }
        let text = unwritten.values().next().and_then(Option::clone).unwrap();
        Program::new(name, &text)
    }
}

/// A seat map in which only the way it goes well has a test.
const SEATS: &str = "\
type User = 1..=5;
type Role = Owner | Member;
state seats: Map[User, Role];
fn owns(by: User) -> Bool = seats.get(by) == Some(Owner);
@guard(owns(by) else NotFound)
@guard(user in seats else NotIn)
rule remove(by: User, user: User) = { seats.remove(user); }
@given(seats -> Map(1 -> Owner, 2 -> Member))
test an_owner_removes = {
  remove(1, user: 2);
  assert seats == Map(1 -> Owner);
}
";

/// The beginning of the example of the documentation.
const WHO: &str = "\
1. who may: m.remove
   given  seat 1 is member
   when   user 1 removes user 1
   today  it is refused: not found. Is that right?
   yes    add to m
            @given(seats -> Map(1 -> Member))
            test remove_fails_not_found = {
              remove(1, user: 1) -> fail NotFound;
            }
";

#[test]
fn a_guard_that_no_check_needs_is_asked_first() {
    let asked = Program::new("who", SEATS).ask(&[]);
    let first = &asked.questions[0];
    assert_eq!((first.about, first.decl.as_str()), (Cost::Who, "m.remove"), "{}", asked.text());
    assert!(asked.text().starts_with(WHO), "{}", asked.text());
    assert!(include_str!("../../../README.md").contains(WHO), "{}", asked.text());
    let order: Vec<Cost> = asked.questions.iter().map(|q| q.about).collect();
    assert!(order.is_sorted() && order.contains(&Cost::Reason), "{order:?}");
}

/// The check for yes holds and the one for no does not; with the change that comes with it, no holds too.
#[test]
fn each_answer_is_a_check_and_only_one_is_green() {
    let program = Program::new("answers", SEATS);
    let asked = program.ask(&[]);
    assert!(asked.questions.len() > 2, "{}", asked.text());
    for q in &asked.questions {
        assert_eq!(program.red_with(&[&q.yes]), Vec::<String>::new(), "{q:#?}");
        assert_eq!(program.red_with(&[&q.no]).len(), 1, "{q:#?}");
        let mend = q.mend.as_ref().unwrap();
        // The program can be made to do the other: then the check for yes is the red one.
        assert_eq!(program.red_with(&[mend, &q.no]), Vec::<String>::new(), "{q:#?}");
        assert_eq!(program.red_with(&[mend, &q.yes]).len(), 1, "{q:#?}");
    }
}

#[test]
fn what_is_answered_is_not_asked_again() {
    let program = Program::new("before", SEATS);
    let asked = program.ask(&[]);
    let answers: Vec<&Request> = asked.questions.iter().map(|q| &q.yes).collect();
    let after = program.with("after", &answers).ask(&[]);
    assert!(after.questions.is_empty(), "{}", after.text());
    assert!(after.text().starts_with("nothing to ask. "), "{}", after.text());
    assert_eq!(after.waiting, 0);
}

/// Two mistakes that one check would notice are one question.
#[test]
fn an_answer_settles_more_than_one_change() {
    let text = "fn fee(days: 0..=9) -> Int = days * 2 + 3;\n";
    let asked = Program::new("settles", text).ask(&[]);
    let settles: Vec<usize> = asked.questions.iter().map(|q| q.settles).collect();
    // `3` for `2` shows from the first day on, the others at once.
    assert_eq!((asked.unnoticed, settles), (4, vec![3, 1]), "{}", asked.text());
}

/// What cost most is asked, though it stands last, and the rest waits.
#[test]
fn ten_at_a_time_and_the_dearest_first() {
    let mut text: String = (0..50).map(|n| format!("fn f{n}(x: 0..=9) -> Bool = x < {};\n", n % 9 + 1)).collect();
    text += "fn price(days: 0..=9) -> Money[USD] = days * 2USD;\n";
    let asked = Program::new("ten", &text).ask(&[]);
    assert_eq!(asked.questions.len(), 10, "{}", asked.text());
    assert_eq!(asked.questions[0].about, Cost::Money, "{}", asked.text());
    assert!(asked.waiting > 0 && asked.tried < 100, "{} {}", asked.waiting, asked.tried);
    assert!(asked.text().ends_with(&format!(", {} wait until these are answered\n", asked.waiting)));
}

#[test]
fn a_red_program_has_another_question_first() {
    let text = format!("{SEATS}test wrong = {{ remove(1, user: 2); }}\n");
    let why = Program::new("red", &text).try_ask(&[]).unwrap_err();
    assert_eq!(why, "m.wrong is red: what the program should do there is said, and it does not");
}

/// Two rows for one `fn`, the first of which makes its table: both answers go in, one after the other.
#[test]
fn two_rows_for_one_table() {
    let program = Program::new("rows", "fn fee(days: 0..=9) -> Int = days * 2 + 3;\n");
    let asked = program.ask(&[]);
    let answers: Vec<&Request> = asked.questions.iter().map(|q| &q.yes).collect();
    assert_eq!(answers.len(), 2);
    assert_eq!(program.red_with(&answers), Vec::<String>::new());
    assert!(program.with("rows-after", &answers).ask(&[]).questions.is_empty());
}

/// What was sent is asked as a test reads it.
#[test]
fn what_is_sent_is_read_as_a_test_reads_it() {
    let text = "\
use cli;
@uses(out.write)
rule greet(n: 1..=9) = { out.line(\"hello {n}\"); }
";
    let asked = Program::new("sent", text).ask(&[]);
    let first = &asked.questions[0];
    assert_eq!((first.about, asked.unsaid), (Cost::Leaves, 0), "{}", asked.text());
    assert!(asked.text().contains("assert out.text == \"hello 1\\n\";"), "{}", asked.text());
}

/// `take("")` is not taken by the changed program, which no test can say: `is_name("")` has an answer in both.
#[test]
fn what_a_rule_does_not_take_is_asked_of_the_fn() {
    let text = "\
fn is_name(t: Text) -> Bool = t.size >= 1;
type Name = Text where is_name(self);
state last: Option[Name] = none;
rule take(name: Name) = { last = Some(name); }
";
    let asked = Program::new("taken", text).ask(&["m.is_name"]);
    let all: Vec<_> = asked.questions.iter().map(|q| (q.decl.as_str(), q.settles)).collect();
    assert_eq!((all, asked.unsaid), (vec![("m.is_name", 3)], 0), "{}", asked.text());
}

/// Which value a rule hands over is asked as any other, and who owns it then is no part of the question.
#[test]
fn a_value_that_is_owned_is_asked_about() {
    let text = "\
type Page(n: Int);
state free: List[Int] = [4, 7];
fn after(n: Int) -> Int = n + 1;
@guard(free.size > 0 else Empty)
rule take() -> own Page = machine { let n = free[0]; free.remove(0); return Page(after(n)); }
";
    let program = Program::new("owned", text);
    let asked = program.ask(&["m.after"]);
    let [q] = &asked.questions[..] else { panic!("{}", asked.text()) };
    assert_eq!((&*q.decl, &*q.today[0], &*q.otherwise[0]), ("m.take", "it gives page (n 5)", "it gives page (n 3)"));
    assert!(asked.text().contains("  take() -> Page(5);\n"), "{}", asked.text());
    assert_eq!(program.red_with(&[&q.yes]), [""; 0]);
    assert_eq!(program.red_with(&[&q.no]).len(), 1);
}

/// The value that tells the two apart is a token: that there is something to ask is said, with the rule, the change and
/// what to look at. The token is not.
#[test]
fn a_secret_is_in_no_question() {
    let text = "\
@secret
type Token = Text;
state uses: Map[Token, Int];
@guard(token in uses else Unknown)
rule burn(token: Token) = { uses.remove(token); }
@given(uses -> Map(\"tok-7\" -> 2))
test one_is_burnt = { burn(\"tok-7\"); }
";
    let program = Program::new("secret", text);
    let asked = program.ask(&[]);
    let guard = asked.hidden.iter().find(|h| h.op == Op::GuardGone).unwrap_or_else(|| panic!("{}", asked.text()));
    assert_eq!(
        (&*guard.decl, &*guard.today, &*guard.otherwise),
        ("m.burn", "it is refused: unknown", "it goes through")
    );
    assert_eq!(guard.private, ["token of m.burn"]);
    let gone = asked.hidden.iter().find(|h| h.op == Op::StatementGone).unwrap_or_else(|| panic!("{}", asked.text()));
    assert_eq!((&*gone.reads, &*gone.today), (&["m.uses".to_string()][..], &*gone.otherwise));
    let said = asked.text() + &asked.reply(&program.loaded).json().to_string();
    assert!(!said.contains("tok-7"), "{said}");
}

/// The note of an order is private and nobody wrote one. A question leaves it out, as the program that has the order does.
#[test]
fn a_private_field_that_nobody_filled_hides_nothing() {
    let text = "\
type User = 1..=5;
type Order(owner: User, paid: Bool = false, @pii note: Option[Text] = none);
state orders: Map[1..=3, Order];
rule pay(by: User, id: 1..=3) = { orders[id].paid = true; }
@guard(orders[id].owner == by else NotYours)
rule cancel(by: User, id: 1..=3) = { orders.remove(id); }
@given(orders -> Map(1 -> Order(2, note: Some(\"for Ana\"))))
test its_owner_cancels = { cancel(2, id: 1); assert orders.size == 0; }
@given(orders -> Map(1 -> Order(2)))
test it_is_paid = { pay(2, id: 1); assert orders[1].paid; }
";
    let program = Program::new("unfilled", text);
    let asked = program.ask(&["m.cancel"]);
    let first = &asked.questions[0];
    assert_eq!((first.about, first.decl.as_str(), asked.hidden.len()), (Cost::Who, "m.cancel", 0), "{}", asked.text());
    assert!(!asked.text().contains("for Ana"), "{}", asked.text());
    assert_eq!(program.red_with(&[&first.yes]), [""; 0]);
    assert_eq!(program.red_with(&[&first.no]).len(), 1);
}

/// `Flag.up` is a name to call and none for a test, and what a use of a kind stands for has no table.
#[test]
fn a_member_and_a_part_of_a_use_are_asked_by_a_test() {
    let house = "\
use vocab;
@allows(module)
kind pair -> Int {
  pub state this: Int = 0;
  pub const most: Int = body;
  @uses(this.write)
  @guard(n < this.most else Full)
  pub rule add(n: 0..=9) = { this = this + n; }
}
";
    let text = "\
use house.pair;
type Flag(high: Int) { rule up(by: 1..=9) = { raised = raised + by; } }
state raised: Int = 0;
fn limit() -> Int = 5;
pair low = limit();
";
    let asked = Program::of("member", &[("m.slg", text), ("house.slg", house)]).ask(&[]);
    assert_eq!(asked.unsaid, 0, "{}", asked.text());
    assert!(asked.text().contains("test flag_up_works = {"), "{}", asked.text());
    assert!(asked.text().contains("test low_add_"), "{}", asked.text());
}

/// Of a `fn` that a rule comes to somebody sees what the rule does with it.
#[test]
fn a_fn_is_asked_through_the_rule_that_calls_it() {
    let text = "\
state left: 0..=100 = 100;
fn more(n: 1..=9) -> Int = n * 2;
rule take(n: 1..=9) = { left = left - more(n); }
";
    let asked = Program::new("through", text).ask(&["m.more"]);
    let first = &asked.questions[0];
    assert_eq!((first.about, first.decl.as_str()), (Cost::Stored, "m.take"), "{}", asked.text());
    assert!(first.at.ends_with("m.slg:2:30"), "{}", asked.text());
}

#[test]
fn the_declarations_of_a_file() {
    let program = Program::new("file", SEATS);
    std::fs::write(program.dir.join("other.slg"), "fn two() -> Int = 2;\n").unwrap();
    let project = Project::open(&program.dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let names = |file: &str| {
        let p = &loaded.program.prog;
        in_file(&project, &loaded, Path::new(file)).map(|all| all.iter().map(|d| p.qualified(p.info(*d))).collect())
    };
    assert_eq!(names("other.slg"), Ok(vec!["other.two".to_string()]));
    assert_eq!(names("none.slg"), Err("the program has no file none.slg".to_string()));
    std::fs::remove_file(program.dir.join("other.slg")).unwrap();
}

/// The reply as a client gets it, whole.
#[test]
fn the_reply() {
    let program = Program::new("reply", SEATS);
    let mut asked = program.ask(&["m.remove"]);
    asked.questions.truncate(1);
    let reply = asked.reply(&program.loaded).json();
    let want = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ask.json");
    let reply = reply.pretty().replace(&shown(&program.dir), "<dir>");
    if std::env::var_os("BLESS").is_some_and(|v| v == "1") {
        std::fs::write(&want, &reply).unwrap();
    }
    assert_eq!(reply, std::fs::read_to_string(&want).unwrap());
}
