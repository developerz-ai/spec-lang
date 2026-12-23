//! What is known of who may see a value, and what is said where one goes where its label is not.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_types::{Checked, Labels, infer, labels};
use support::{expressions, program};

const TYPES: &str = "
type User(@pii name: Text, @secret key: Text, age: Int = 0);
@secret type Pin = Text where four(self);
fn four(t: Text) -> Bool = t.size == 4;
state users: Map[Int, User];
state pins: List[Pin];
";

fn read(p: &Program) -> (Labels, Vec<Diag>) {
    let (typed, errors) = infer(p);
    assert!(errors.is_empty(), "{errors:?}");
    labels(p, &typed)
}

/// The labels of each expression that is written `text`, joined.
fn of(p: &Program, labels: &Labels, text: &str) -> String {
    let all: Vec<_> = expressions(p).into_iter().filter(|e| p.snippet(e.span) == text).collect();
    assert!(!all.is_empty(), "no `{text}`");
    all.iter().fold(Default::default(), |out: spec_lang_ir::LabelSet, e| out.join(labels.at(e.span))).to_string()
}

#[test]
fn a_value_has_the_labels_of_what_it_is_made_of() {
    let p = program(&format!(
        "{TYPES}
fn same(t: Text) -> Text = t;
fn sum(us: List[User]) -> Int = us.fold(0, (n, u) => n + u.age);
fn all(us: List[User], u: User, code: Text) -> Int = {{
  us.size; u.age; u.name; u.key == code; us.map(it.key); us.map(it.age); us.filter(it.name == code);
  same(code); same(u.key); u == u; pins.size; users[1]; users[1].key; sum(us);
  if u.name == \"\" then 1 else 2;
  u.with(key: u.key); u.with(age: u.key.size);
  let pair = match u {{ User(n, key: k) => (n, k); }}
  return 1;
}}"
    ));
    let (labels, errors) = read(&p);
    assert!(errors.is_empty(), "{errors:?}");
    let has = |text: &str| of(&p, &labels, text);
    for open in ["us.size", "u.age", "us.map(it.age)", "same(code)", "users[1]", "sum(us)", "u.with(key: u.key)"] {
        assert_eq!(has(open), "", "{open}");
    }
    for pii in ["u.name", "us.filter(it.name == code)", "if u.name == \"\" then 1 else 2"] {
        assert_eq!(has(pii), "@pii", "{pii}");
    }
    for secret in ["u.key == code", "us.map(it.key)", "same(u.key)", "users[1].key", "pins.size"] {
        assert_eq!(has(secret), "@secret", "{secret}");
    }
    assert_eq!(has("u.with(age: u.key.size)"), "@secret");
    // To compare two is to look at all that is in them.
    assert_eq!(has("u == u"), "@pii @secret");
    assert_eq!((has("n"), has("k")), ("@pii".into(), "@secret".into()));
}

/// Whoever is shown what runs in a body sees its parameters: they have what any call gives them.
#[test]
fn a_parameter_has_what_the_program_gives_it() {
    let p = program(&format!(
        "{TYPES}fn size(t: Text) -> Int = t.size;\nfn both(u: User) -> Int = size(\"a\") + size(u.key);"
    ));
    let (labels, _) = read(&p);
    let param = |f: &str| {
        let f = p.fns.iter().find(|d| d.info.name == f).unwrap();
        labels.at(f.params[0].span).to_string()
    };
    assert_eq!((param("size"), param("both")), ("@secret".into(), String::new()));
    // A claim of a labelled type asks its value.
    assert_eq!(param("four"), "@secret");
    assert_eq!(of(&p, &labels, "size(\"a\")"), "");
}

/// Nobody writes the call of a subject.
#[test]
fn a_subject_of_a_flow_gets_the_caller_and_the_row() {
    let p = program(
        "type Step = Open | Shut;
type Door(step: Step);
@secret state doors: Map[Int, Door];
fn may(by: Int, d: Door) -> Bool = d.step == Open and by > 0;
@edge(Open -> Shut, via: shut, by: may)
flow Life(at: Door.step);
@access(true)
@uses(doors.write)
rule shut(@pii by: Int, id: Int) = { doors[id].step = Shut; }",
    );
    let (labels, errors) = read(&p);
    assert!(errors.is_empty(), "{errors:?}");
    let params = &p.fns.iter().find(|d| d.info.name == "may").unwrap().params;
    assert_eq!(params.iter().map(|x| labels.at(x.span).to_string()).collect::<Vec<_>>(), ["@pii", "@secret"]);
}

/// Its text holds the key of a run and the data of its error.
#[test]
fn a_dead_letter_has_the_labels_of_what_failed() {
    let dead = |task: &str| {
        let p = program(&format!(
            "type Lost(@pii name: Text);\n{task} = {{ if n == \"\" {{ fail Lost(n); }} }}
test t = {{ send.start(\"\"); assert tasks.dead == []; }}"
        ));
        let (labels, errors) = read(&p);
        assert!(errors.is_empty(), "{errors:?}");
        of(&p, &labels, "tasks.dead")
    };
    assert_eq!(dead("task send(@pii n: Text)"), "@pii");
    assert_eq!(dead("@idempotent(k) task send(@pii n: Text, @secret k: Text = \"\")"), "@pii @secret");
}

#[test]
fn an_error_says_the_way_the_value_took_and_the_label_that_would_let_it() {
    let p = program(&format!(
        "{TYPES}
state longest: Int = 0;
fn size(t: Text) -> Int = t.size;
@uses(longest.write, users.read)
rule look(id: Int) = {{
  let n = size(users[id].key);
  if n > 3 {{ longest = 1; }}
}}"
    ));
    let (_, errors) = read(&p);
    let [d] = errors.as_slice() else { panic!("{errors:?}") };
    assert_eq!((d.code, p.snippet(d.span.unwrap())), ("E-LABEL-FLOW", "1"));
    assert_eq!(d.message, "a `@secret` value goes to the state `longest`, which is not `@secret`");
    let way: Vec<&str> = d.notes.iter().map(|n| n.rsplit_once(" (").unwrap().0).collect();
    assert_eq!(
        way,
        [
            "the field `key` is `@secret`",
            "`users[id].key` reads it",
            "`size` gets it as `t`",
            "`size` gives what it made of it",
            "it is `n`",
            "`n > 3` decides what runs",
        ]
    );
    let [a] = d.alternatives.as_slice() else { panic!("{:?}", d.alternatives) };
    let [e] = a.edits.as_slice() else { panic!("{:?}", a.edits) };
    assert_eq!((e.text.as_str(), p.snippet(p.states[2].info.span)), ("@secret ", "state longest: Int = 0;"));
    assert_eq!((e.span.lo, e.span.hi), (p.states[2].info.span.lo, p.states[2].info.span.lo));
}

#[test]
fn a_program_without_labels_costs_nothing() {
    let p = program("type User(name: Text);\nfn hello(u: User) -> Text = \"hello {u.name}\";");
    let checked = Checked::typed(p).unwrap();
    assert!(checked.labels.is_empty());
}

/// Which user it is tells nothing of them.
#[test]
fn an_id_has_nothing_of_what_it_names() {
    let p = program(&format!(
        "{TYPES}
state by_id: Map[Id[User], User];
fn known(a: Id[User], b: Id[User]) -> Bool = a == b or a in by_id;
fn shown(a: Id[User]) -> Text = \"{{a}}\";"
    ));
    let (labels, errors) = read(&p);
    assert!(errors.is_empty(), "{errors:?}");
    for open in ["a == b", "a in by_id", "\"{a}\""] {
        assert_eq!(of(&p, &labels, open), "", "{open}");
    }
}
