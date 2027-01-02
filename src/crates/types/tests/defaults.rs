//! A parameter that is left out gets its default, also from whoever stands in no text of the program: a command, a request,
//! the clock, an event, a law, `run`. In the body it has the labels of that, whoever calls.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_ir::{Program, load_project};
use spec_lang_types::{Checked, infer, labels};
use std::fs;
use std::path::Path;
use support::{expressions, program};

const NAMES: &str = "use cli;
use http;
@secret type Pin = Text;
type Box(@secret key: Text, no: Int = 0);
@secret state held: Map[Int, Text];
const key: Pin = \"k\";
const box: Box = Box(\"k\");
event sold(n: Int);
fn pin_of(n: Int) -> Pin = \"{n}\";
fn held_of(n: Int) -> Text = held[n];
fn passed(x: Text = key) -> Text = x;
fn again(x: Text = passed()) -> Text = x;
";

/// A default by where its label is written, and the first thing that is told of it.
const DEFAULTS: [(&str, &str); 6] = [
    ("pin_of(n)", "the type of `pin_of` is `@secret`"),
    ("held_of(n)", "the state `held` is `@secret`"),
    ("key", "the type of `key` is `@secret`"),
    ("box.key", "the field `key` is `@secret`"),
    ("again()", "the type of `key` is `@secret`"),
    ("if n > 1 then key else \"x\"", "the type of `key` is `@secret`"),
];

/// What calls a declaration that no text of the program does. `HOW` stands for its parameters, a value goes out in `OUT`.
const DOORS: [(&str, &str); 14] = [
    ("a command", "@on(cli(\"door\")) @uses(out.write) pub rule door(n: Int, HOW) = { OUT }"),
    ("a get", "@on(http.get(\"/door\")) @access(true) pub fn door(n: Int, HOW) -> Text = \"{t}\";"),
    ("a post", "@on(http.post(\"/door\")) @access(true) @uses(out.write) pub rule door(n: Int, HOW) = { OUT }"),
    ("the clock", "@on(every(1h)) @uses(out.write) rule door(n: Int = 1, HOW) = { OUT }"),
    ("an event", "@on(sold) @uses(out.write) rule door(n: Int, HOW) = { OUT }"),
    (
        "an event that is sent",
        "@on(sold) @uses(out.write) rule door(n: Int, HOW) = { OUT }\n@uses(sold.emit) rule sell() = { sold.emit(1); }",
    ),
    ("a task", "@uses(out.write) task door(n: Int, HOW) = { OUT }"),
    (
        "a task of a rule",
        "@uses(out.write) task door(n: Int, HOW) = { OUT }
@on(cli(\"go\")) rule go() = { door.start(1, t: \"x\"); }",
    ),
    (
        "the end of a task",
        "type Off();
@uses(out.write) rule door(n: Int, HOW) = { OUT }
@retry(2, on: Off, exhausted: door) @fails(Off) task work(n: Int) = { fail Off(); }",
    ),
    ("an app, a rule", "@uses(out.write) pub rule door(n: Int, HOW) = { OUT }"),
    ("an app, a query", "pub fn door(n: Int, HOW) -> Text = \"{t}\";"),
    ("a law", "@uses(out.write) rule door(n: Int, HOW) = { OUT }\nlaw all(r: Trace[door]) = r.steps.size >= 0;"),
    ("a test", "@uses(out.write) rule door(n: Int, HOW) = { OUT }\ntest one = { door(1); }"),
    // Whoever gives it each time has a default that is none.
    (
        "a call that gives it",
        "@uses(out.write) rule door(n: Int, HOW) = { OUT }\n@uses(out.write) rule go() = { door(1, t: \"x\"); }",
    ),
];

fn read(p: &Program) -> Vec<Diag> {
    let (typed, errors) = infer(p);
    assert!(errors.is_empty(), "{errors:?}");
    labels(p, &typed).1
}

fn with(door: &str, how: &str) -> Program {
    program(&format!("{NAMES}{}\n", door.replace("HOW", how).replace("OUT", "out.line(t);")))
}

#[test]
fn a_default_has_its_labels_for_whoever_calls() {
    for (door, text) in DOORS {
        for (default, from) in DEFAULTS {
            let p = with(text, &format!("t: Text = {default}"));
            let errors = read(&p);
            let [d] = errors.as_slice() else { panic!("{door}, {default}: {errors:?}") };
            // Where it goes out, and not where the default stands.
            assert_eq!((d.code, p.snippet(d.span.unwrap())), ("E-LABEL-FLOW", "t"), "{door}, {default}");
            let way: Vec<&str> = d.notes.iter().map(|n| n.rsplit_once(" (").unwrap().0).collect();
            assert_eq!(way.first(), Some(&from), "{door}, {default}: {way:?}");
            let is_named = format!("`t` is `{default}` where nobody gives it");
            assert!(way.contains(&is_named.as_str()), "{door}, {default}: {way:?}");
        }
        assert_eq!(read(&with(text, "t: Text = \"x\"")), [], "{door}");
    }
}

/// The label on the parameter says it to whoever reads the declaration, and lets nothing more out.
#[test]
fn a_label_on_the_parameter_says_it_too() {
    for (door, text) in DOORS {
        let errors = read(&with(text, "@secret t: Text = key"));
        assert_eq!(errors.iter().map(|d| d.code).collect::<Vec<_>>(), ["E-LABEL-FLOW"], "{door}: {errors:?}");
        let kept = text.replace("OUT", "").replace("\"{t}\"", "\"\"");
        assert_eq!(read(&with(&kept, "@secret t: Text = key")), [], "{door}");
        // Nothing goes out: nothing has to be written.
        assert_eq!(read(&with(&kept, "t: Text = key")), [], "{door}");
    }
}

/// What one call leaves out says nothing of what another one gives.
#[test]
fn a_call_that_gives_it_gets_no_label() {
    let p = program(&format!("{NAMES}rule all() = {{ passed(\"a\"); passed(); again(\"a\"); again(); }}"));
    let (typed, _) = infer(&p);
    let (labels, errors) = labels(&p, &typed);
    assert!(errors.is_empty(), "{errors:?}");
    let of = |text: &str| {
        let e = expressions(&p).into_iter().find(|e| p.snippet(e.span) == text);
        labels.at(e.unwrap().span).to_string()
    };
    assert_eq!(["passed(\"a\")", "again(\"a\")"].map(of), ["", ""]);
    assert_eq!(["passed()", "again()"].map(of), ["@secret", "@secret"]);
}

/// Whoever shows a call knows the parameter alone.
#[test]
fn a_parameter_says_what_its_default_has() {
    let p = with("rule door(n: Int, HOW) = { }\nlaw all(r: Trace[door], HOW) = r.steps.size >= 0;", "t: Text = key");
    let checked = Checked::typed(p).unwrap();
    let p = &checked.prog;
    let rule = p.rules.iter().find(|r| r.info.name == "door").unwrap();
    let law = p.laws.iter().find(|l| l.info.name == "all").unwrap();
    let said = [&rule.params[0], &rule.params[1], &law.params[1]].map(|x| p.labels_of_param(x).to_string());
    assert_eq!(said, ["", "@secret", "@secret"]);
}

/// Nobody here reads what a body in another language does with it, or whoever is shown what a pretend keeps.
#[test]
fn a_place_that_is_read_elsewhere_says_it() {
    for (text, says) in [
        ("fn far(t: Text = key) -> Int = foreign rust \"far\";", "the parameter `t` of the foreign `far`"),
        ("rule far(t: Text = key) = foreign rust \"far\";", "the parameter `t` of the foreign `far`"),
        (
            "rule far(t: Text) = foreign rust \"far\";\nrule go() = { far(key); }",
            "the parameter `t` of the foreign `far`",
        ),
        (
            "event bought(n: Int, t: Text = key);\nrule go() = { bought.emit(1); }",
            "the parameter `t` of the event `bought`",
        ),
        (
            "event bought(@secret by: Text, t: Text = by);\nrule go() = { bought.emit(key); }",
            "the parameter `t` of the event `bought`",
        ),
        (
            "task work(@secret by: Text, t: Text = by) = { }\nrule go() = { work.start(key); }",
            "the parameter `t` of the task `work`",
        ),
    ] {
        let errors = read(&program(&format!("{NAMES}{text}")));
        let [d] = errors.as_slice() else { panic!("{text}: {errors:?}") };
        assert_eq!(d.message, format!("a `@secret` value goes to {says}, which is not `@secret`"), "{text}");
        let labelled = text.replacen("t: Text", "@secret t: Text", 1);
        assert_eq!(read(&program(&format!("{NAMES}{labelled}"))), [], "{labelled}");
    }
}

/// A report shows what a pretend keeps by what its declaration says.
#[test]
fn what_a_pretend_begins_with_is_kept_there() {
    let of = |all: &str| {
        let vault = "@uses(vault.write)
handler vault { @uses(vault.write) rule put(by: Text); test sizes -> List[Int]; }";
        let kept = format!(
            "handler Kept({all}: mut List[Text] = [key]) = {{ vault.put(by) -> all.push(by); vault.sizes -> []; }}"
        );
        let errors = read(&program(&format!("{NAMES}{vault}\n{kept}")));
        errors.into_iter().map(|d| d.message).collect::<Vec<_>>()
    };
    assert_eq!(of("all"), ["a `@secret` value goes to the parameter `all`, which is not `@secret`"]);
    assert_eq!(of("@secret all"), [""; 0]);
}

/// A field that is left out is one of a value that the program makes: the value has the label from there on.
#[test]
fn a_default_of_a_field_goes_with_the_value() {
    let of = |more: &str| read(&program(&format!("{NAMES}type Card(n: Int, t: Text = again());\n{more}"))).len();
    assert_eq!(of("state all: List[Card];\nrule door(n: Int) = { all.push(Card(n)); }"), 1);
    assert_eq!(of("state all: List[Card];\nrule door(n: Int) = { all.push(Card(n, t: \"x\")); }"), 0);
    assert_eq!(of("rule door(c: Card = Card(1)) = { out.line(c.t); }"), 1);
}

/// A library that shows its own default is wrong itself: no argument of the program brought the value there. What only
/// gives it is right, and the program that shows that is not.
#[test]
fn a_default_of_a_library_is_told_where_it_goes_out() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("a-library-with-defaults");
    let put = |file: &str, text: &str| {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::write(dir.join(file), text).unwrap();
    };
    let library = "@secret type Mark = Text;
const seal: Mark = \"7351\";
state sent: List[Text];
@uses(sent.write) pub rule sign(text: Text, mark: Text = seal) = { sent.push(mark); }
pub fn held(@secret mark: Text = seal) -> Text = mark;
";
    put("libs/post/contract.slg", library);
    put(
        "src/main.slg",
        "use cli;
use post;
rule given() = { post.sign(\"a\", mark: \"b\"); }
@on(cli(\"say\")) pub rule say(t: Text = post.held()) = { out.line(t); }
",
    );
    let p = load_project(&dir.join("src")).unwrap_or_else(|e| panic!("{}", e.render()));
    let errors = read(&p);
    let told: Vec<_> = errors
        .iter()
        .map(|d| (p.location(d.span.unwrap()).to_string(), d.notes.last().unwrap().rsplit_once(" (").unwrap().0))
        .map(|(at, from)| (at.rsplit_once('/').unwrap().1.to_string(), from))
        .collect();
    assert_eq!(
        told,
        [
            ("main.slg:4:66".to_string(), "`t` is `post.held()` where nobody gives it"),
            ("contract.slg:4:68".to_string(), "`mark` is `seal` where nobody gives it"),
        ]
    );
}
