//! Bodies for a hole: what is offered holds as it is pasted, and where two of them differ the program is asked.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_testing::{Config, Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::edit::{Request, propose};
use spec_lang_verbs::fill::{Filled, Tries, fill, missing};
use spec_lang_verbs::{Loaded, Overlay, Project};
use std::path::Path;

struct Program {
    project: Project,
    loaded: Loaded<Checked>,
}

impl Program {
    fn new(name: &str, text: &str) -> Program {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fill-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.slg"), text).unwrap();
        let project = Project::open(&dir).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        let loaded = project.check(&Overlay::new()).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        Program { project, loaded }
    }

    fn try_fill(&self, name: Option<&str>, config: Config) -> Result<Filled, String> {
        fill(&self.project, &Overlay::new(), &self.loaded, name, Tries { config, ..Tries::default() }, &Store::Off)
    }

    fn fill(&self) -> Filled {
        self.try_fill(None, Config::default()).unwrap()
    }

    /// The red checks when these edits are made, one after the other.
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
}

fn bodies(f: &Filled) -> Vec<&str> {
    f.bodies.iter().map(|b| b.body.as_str()).collect()
}

/// Whatever is offered passes when it is pasted, and each answer to a question holds for exactly the bodies it names.
fn is_sound(p: &Program, f: &Filled) {
    for b in &f.bodies {
        assert_eq!(p.red_with(&[&b.edit]), Vec::<String>::new(), "{}", b.body);
    }
    for q in &f.questions {
        assert!(q.choices.len() > 1);
        assert_eq!(f.questions.iter().filter(|other| other.lines == q.lines).count(), 1, "asked twice");
        for c in &q.choices {
            assert!(!c.bodies.is_empty(), "{q:?}");
            for (i, b) in f.bodies.iter().enumerate() {
                let is_green = p.red_with(&[&b.edit, &c.check]).is_empty();
                assert_eq!(is_green, c.bodies.contains(&i), "{} and {}", b.body, c.then);
            }
        }
    }
}

/// Two behaviours are a question: here nothing says what comes of 0 and of numbers below it.
#[test]
fn cases_that_say_too_little_are_a_question() {
    let p = Program::new("two", "@cases((2) -> 4)\nfn f(n: Int) -> Int = ?f;\n");
    let f = p.fill();
    assert!(f.bodies.len() > 1, "{}", f.text());
    assert!(!f.questions.is_empty(), "{}", f.text());
    is_sound(&p, &f);
}

#[test]
fn enough_cases_leave_one_body() {
    let p = Program::new("one", "@cases((2) -> 5, (3) -> 7, (0) -> 1, (-4) -> -7)\nfn f(n: Int) -> Int = ?f;\n");
    let f = p.fill();
    assert_eq!(f.bodies.first().map(|b| b.body.as_str()), Some("n + n + 1"), "{}", f.text());
    is_sound(&p, &f);
}

/// A law says what the cases do not.
#[test]
fn a_law_takes_away_what_the_cases_leave() {
    let cases = "@cases((3, 5) -> 5)\nfn top(a: Int, b: Int) -> Int = ?top;\n";
    let laws = "law above(a: Int, b: Int) = top(a, b) >= a and top(a, b) >= b;\nlaw one(a: Int, b: Int) = top(a, b) == a or top(a, b) == b;\n";
    let open = Program::new("open", cases);
    assert_eq!(bodies(&open.fill()).first(), Some(&"b"));
    let p = Program::new("lawful", &format!("{cases}{laws}"));
    let f = p.fill();
    assert!(!f.bodies.is_empty(), "{}", f.text());
    assert!(!bodies(&f).contains(&"b"), "{}", f.text());
    is_sound(&p, &f);
}

/// An expression in the middle of a body.
#[test]
fn a_part_of_a_body_is_found_by_running_it() {
    let inside = "@cases((2, 3) -> 7, (4, 5) -> 21, (0, 9) -> 1)\nfn more(a: Int, b: Int) -> Int = { let all: Int = ?all; return all + 1; }\n";
    let p = Program::new("inside", inside);
    let f = p.fill();
    assert_eq!(bodies(&f).first(), Some(&"a * b"), "{}", f.text());
    is_sound(&p, &f);
}

#[test]
fn a_guard_comes_from_what_a_test_expects() {
    let text = "\
state left: Int = 3;
@guard(?enough else Empty)
rule take(n: 1..=9) = { left = left - n; }
test some = { take(2); left -> 1; }
test all = { take(3); left -> 0; }
test many = { take(4) -> fail Empty; }
";
    let p = Program::new("guard", text);
    let f = p.fill();
    assert_eq!(bodies(&f).first(), Some(&"n <= left"), "{}", f.text());
    is_sound(&p, &f);
}

/// A check that comes to something else that nobody has written here speaks neither for a body nor against it.
#[test]
fn a_check_that_is_blocked_says_nothing() {
    let text = "\
state left: Int = 5;
fn crc(n: Int) -> Int = foreign c \"zlib#crc32\";
@guard(?open else Empty)
rule take(n: 1..=9) = { left = left - n; }
rule give(n: 1..=9) = { left = ?next; }
test some = { take(2); left -> 3; }
test all = { take(5); left -> 0; }
test many = { take(6) -> fail Empty; left -> 5; }
test back = { give(4); left -> 9; give(1); left -> 10; }
test both = { take(3); give(2); left -> 4; }
test outside = { take(1); give(1); assert crc(left) == 7; }
test abroad = { give(1); assert crc(left) == 7; }
";
    let p = Program::new("blocked", text);
    for (name, body, said) in
        [("open", "n <= left", vec!["m.all", "m.many", "m.some"]), ("next", "n + left", vec!["m.back"])]
    {
        let f = p.try_fill(Some(name), Config::default()).unwrap();
        assert_eq!(bodies(&f).first(), Some(&body), "{}", f.text());
        let passed: Vec<&str> = f.bodies[0].checks.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(passed, said, "{name}");
    }
}

/// What nobody asks for is no answer.
#[test]
fn without_a_check_nothing_is_said_to_be_right() {
    let p = Program::new("unasked", "fn f(n: Int) -> Int = ?f;\n");
    let f = p.fill();
    assert!(!f.bodies.is_empty() && f.bodies.iter().all(|b| b.checks.is_empty()), "{}", f.text());
}

/// The nearest miss says which case is in the way.
#[test]
fn what_contradicts_itself_has_a_nearest_miss() {
    let p = Program::new("miss", "@cases((1) -> 1, (2) -> 2, (2) -> 3)\nfn f(n: Int) -> Int = ?f;\n");
    let few = Tries { steps: 200_000, ..Tries::default() };
    let small = fill(&p.project, &Overlay::new(), &p.loaded, None, few, &Store::Off).unwrap();
    assert!(small.bodies.is_empty());
    let near = small.nearest.unwrap();
    assert_eq!((near.passes, near.of), (2, 3));
    assert!(near.fails.unwrap().contains("case["));
}

#[test]
fn which_hole_is_meant() {
    let text = "@cases((1) -> 2)\nfn f(n: Int) -> Int = ?a;\n@cases((1) -> 0)\nfn g(n: Int) -> Int = ?b;\n";
    let p = Program::new("which", text);
    let names: Vec<String> = missing(&p.loaded).into_iter().map(|m| format!("{} {}", m.hole, m.ty)).collect();
    assert_eq!(names, ["?a Int", "?b Int"]);
    let why = |name| p.try_fill(name, Config::default()).unwrap_err();
    assert_eq!(why(None), "name one hole: ?a in m.f, ?b in m.g");
    assert_eq!(why(Some("c")), "`c` is no hole here; there are: ?a in m.f, ?b in m.g");
    for name in ["b", "?b", "g", "m.g", "g?b", "m.g?b"] {
        let f = p.try_fill(Some(name), Config::default()).unwrap();
        assert_eq!(f.hole.decl, "m.g");
    }
    // Two of one name are told apart by where they are.
    let same = Program::new("same", &text.replace("?b", "?a"));
    let names: Vec<String> = missing(&same.loaded).into_iter().map(|m| m.name).collect();
    assert_eq!(names, ["m.f", "m.g"]);
    let none = Program::new("none", "fn f(n: Int) -> Int = n;\n");
    assert!(none.try_fill(None, Config::default()).unwrap_err().contains("no hole"));
}

/// What stands around a hole: its type, and every name with its own.
#[test]
fn the_names_in_scope() {
    let text = "\
type Line(price: Int, qty: Int);
const most: Int = 9;
state seen: Int = 0;
fn less(n: Int) -> Int = n - 1;
fn total(line: Line) -> Int = { let twice = 2; return ?total; }
";
    let p = Program::new("around", text);
    let m = &missing(&p.loaded)[0];
    let named =
        |of: &[spec_lang_verbs::fill::Named]| of.iter().map(|n| format!("{}{}", n.name, n.form)).collect::<Vec<_>>();
    assert_eq!((m.ty.as_str(), named(&m.locals)), ("Int", vec!["line: Line".to_string(), "twice: Int".to_string()]));
    assert_eq!(named(&m.names), ["most: Int", "seen: Int", "less(n: Int) -> Int"]);
    assert_eq!(m.members.len(), 1);
}

/// The answer is the same however many work on it, and each time.
#[test]
fn the_answer_does_not_depend_on_the_jobs() {
    let p = Program::new(
        "jobs",
        "@cases((2) -> 4, (3) -> 6)\nfn f(n: Int) -> Int = ?f;\nlaw even(n: Int) = f(n) mod 2 == 0;\n",
    );
    let with = |jobs| p.try_fill(None, Config { jobs, ..Config::default() }).unwrap();
    assert_eq!(with(1), with(4));
    assert_eq!(with(1), with(1));
}
