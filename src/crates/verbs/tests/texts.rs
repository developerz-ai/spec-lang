//! A text that is made of a value has the labels of all that is in the value. Every way to make one times every way in
//! which a labelled part is in a value times every place where the text goes is a program of its own: each is refused, or
//! what is in the part does not come out of it. The same program without the label is right, and there the interpreter
//! shows that it would have come out.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_testing::Config;
use spec_lang_verbs::run::{Line, run};
use spec_lang_verbs::{Overlay, Project};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What stands in the labelled part.
const PLANTED: &str = "HIDEME7";

/// `L` is the label. A row uses what it needs of these.
const HEAD: &str = r#"use cli;
use errors;
type Person(name: Text, L mail: Text);
L type Mail = Text where self.size <= 60;
type In(at: Person);
type Way = Known(who: Person) | Said(mail: Mail) | Nobody;
type Which[T] = One(it: T) | Two(mail: Mail, it: T) | None;
type Tag[T](L of: T, n: Int);
type Box[T](held: T, more: List[T] = []);
type Tree(at: Person, under: List[Tree] = []);
type Pair = (Int, Person);
type Holds(to: Mail);
const HER: Person = Person("ana", mail: "HIDEME7");
type Kept(n: Int, who: Person = HER);
state flags: Map[Text, Int];
state people: Map[Int, Person];
state last: Text = "";
error Told(text: Text) = "no";
fn made(L mail: Text) -> Person = Person("ana", mail: mail);
fn same[T](x: T) -> T = x;
fn shown[T](x: T) -> Text = "{x}";
fn boxed[T](x: T) -> Text = shown(Box(x));
fn lined[T](all: List[T]) -> Text = all.map(x => "{x}").join(",");
fn asked[T](x: T, by: (T) -> Text) -> Text = by(x);
fn way[T](x: T) -> Text = asked(x, y => "{y}");
fn later[T](x: T) -> ((T) -> Text) = y => "{y}";
fn second[A, B](a: A, b: B) -> Text = "{b}";
fn swapped[A, B](a: A, b: B) -> Text = second(b, a);
fn maybe[T](x: T, y: Option[T] = none) -> Text = "{y}";
fn often[T](x: T, n: Int) -> Text = if n == 0 then "{x}" else often(x, n - 1);
fn keeps[T](x: T) -> ((Int) -> Text) = n => "{n}{x}";
fn both[A, B, C](f: (A) -> B, g: (B) -> C) -> ((A) -> C) = x => g(f(x));
fn pairs[T](all: List[T]) -> List[(Int, T)] = all.map(x => (1, x));
fn alike[T](a: T, b: T) -> Bool = a == b;
rule gives(L mail: Text) -> Person = Person("ana", mail: mail);
rule fills(to: mut List[Person], L mail: Text) = { to.push(Person("ana", mail: mail)); }
"#;

/// For the rows with an error that has the labelled part. It may be `@pii`; a `@secret` one is refused where it is declared.
const ERRORS: &str = r#"error Private(L mail: Text) = "no";
error Of(who: Person) = "no";
rule refuses(L mail: Text) = { fail Private(mail); }
rule refuses_whole(L mail: Text) = { fail Of(Person("ana", mail: mail)); }
"#;

/// For the row that shows such a value where it is made: with `@secret` that is refused whoever calls it.
const TAGGED: &str = "fn tagged[T](x: T) -> Text = \"{Tag(x, n: 1)}\";\n";

/// Each way in which a labelled part is in a value `v`: its name, and what comes before the text.
const PARTS: [(&str, &str); 48] = [
    ("a value bound by a loop", "for v in [p] { REST }"),
    ("one bound by a match", "match Some(p) { Some(v) => { REST } none => { } }"),
    ("one bound by a condition", "if Some(p).is(Some(v)) { REST }"),
    ("a list that is added to", "var v: List[Person] = []; v.push(p);"),
    ("a map that is written to", "var v: Map[Int, Person] = Map(); v[1] = p;"),
    ("a field that is written to", "var v = Person(\"bob\", mail: \"\"); v.mail = mail;"),
    ("a place that is lent", "var v: List[Person] = []; fills(mut v, mail: mail);"),
    ("what stands behind an `else`", "let v = people[9] else p;"),
    ("what a filter leaves", "let v = [p].filter(x => x.name == \"ana\");"),
    ("a constant", "let v = HER;"),
    ("the default of a field", "let v = Kept(1);"),
    ("a labelled field that is a type parameter", "let v = Tag(mail, n: 1);"),
    ("a variant with a type parameter", "let v = One(p);"),
    ("one with a labelled type beside it", "let v = Two(mail, it: 1);"),
    ("a field", "let v = p;"),
    ("a field of a field", "let v = In(p);"),
    ("the field of a variant", "let v = Said(mail);"),
    ("a field of the field of a variant", "let v = Known(p);"),
    ("another variant of its type", "var v = Known(p); if mail == \"none\" { v = Nobody; }"),
    ("an item of a list", "let v = [p];"),
    ("an item of a list in a list", "let v = [[p]];"),
    ("an item of a set", "let v = Set(p);"),
    ("a value of a map", "let v = Map(1 -> p);"),
    ("a key of a map", "let v = Map(p -> 1);"),
    ("an entry of a map", "let v = Map(1 -> p).entries;"),
    ("what may be there", "let v = Some(p);"),
    ("a part of a tuple", "let v = (1, p);"),
    ("a part of a tuple in a list", "let v = [(1, [p])];"),
    ("an alias of it", "let v: Pair = (1, p);"),
    ("a type with the label", "let v: Mail = mail;"),
    ("a list of a type with the label", "let of: Mail = mail; let v = [of];"),
    ("a field of a type with the label", "let v = Holds(mail);"),
    ("what stands for a type parameter", "let v = Box(p);"),
    ("the same, in a list of it", "let v = Box(Person(\"bob\", mail: \"\"), more: [p]);"),
    ("the same, twice", "let v = Box(Box(p));"),
    ("a type that is in itself", "let v = Tree(p);"),
    ("the same, below", "let v = Tree(Person(\"bob\", mail: \"\"), under: [Tree(p)]);"),
    ("what a `fn` gives", "let v = made(mail);"),
    ("what a `fn` with a type parameter gives", "let v = same([p]);"),
    ("what a rule gives", "let v = gives(mail);"),
    ("what a call came to, done", "let v = try_call(gives(mail));"),
    ("what a call came to, refused", "let v = try_call(refuses(mail));"),
    ("the same, a field of the data", "let v = try_call(refuses_whole(mail));"),
    ("the same, in what may be there", "let v = [Some(try_call(refuses(mail)))];"),
    ("a value of a state", "people[1] = p; let v = people[1];"),
    ("a state", "people[1] = p; let v = people;"),
    ("a value changed in part", "let v = Person(\"bob\", mail: mail).with(name: \"cid\");"),
    ("a value under a condition", "let v = if p.name == \"ana\" then [p] else [];"),
];

/// Each way to make a text `t` of `v`, and whether what is in it stands in the text.
const TEXTS: [(&str, &str, bool); 32] = [
    ("in a record made there", "let t = tagged(v);", true),
    ("the second of two", "let t = second(1, v);", true),
    ("the first of two, the other way round", "let t = swapped(v, 1);", true),
    ("for a parameter with a default", "let t = maybe(v, y: Some(v));", true),
    ("by one that calls itself", "let t = often(v, 3);", true),
    ("by a function that such a one keeps it in", "let f = keeps(v); let t = f(1);", true),
    ("by two functions put together", "let f = both(x => [x], x => \"{x}\"); let t = f(v);", true),
    ("in pairs", "let t = \"{pairs([v])}\";", true),
    ("whether it matches", "let s = \"{v}\"; let t = if s.matches(re\"a.*\") then \"yes\" else \"no\";", false),
    ("how many are like it", r#"let few = [1].filter(x => shown(v) == "a"); let t = "{few.size}";"#, false),
    ("how often a loop runs", "var n = 0; while n < shown(v).size { n = n + 1; } let t = \"{n}\";", false),
    ("in a text", r#"let t = "{v}";"#, true),
    ("in a text in a text", r#"let s = "{v}"; let t = "{s}!";"#, true),
    ("by a `fn` with a type parameter", "let t = shown(v);", true),
    ("by one that calls another", "let t = boxed(v);", true),
    ("by one with a list", "let t = lined([v]);", true),
    ("by one that gives a function its value", "let t = way(v);", true),
    ("by a function that such a one gives", "let f = later(v); let t = f(v);", true),
    ("by such a function for each item", r#"let t = [v].map(later(v)).join(",");"#, true),
    ("by a function", "let t = asked(v, x => \"{x}\");", true),
    ("by a function that has it", "let t = asked(1, x => \"{x}{v}\");", true),
    ("joined", r#"let t = [v].map(x => "{x}").join(", ");"#, true),
    ("folded", r#"let t = [v].fold("", (out, x) => "{out}{x}");"#, true),
    ("a key of a map", r#"let t = Map(v -> 1).keys.map(k => "{k}").join(",");"#, true),
    ("a part of a match", r#"let t = match Some(v) { Some(x) => "{x}"; none => ""; }"#, true),
    ("the bytes of a text", r#"let s = "{v}"; let t = s.bytes.text() else "";"#, true),
    ("a piece of a text", r#"let s = "{v}"; let t = s.split("zz")[0];"#, true),
    ("the size of a text", r#"let s = "{v}"; let t = "{s.size}";"#, false),
    ("`==` with a text", r#"let s = "{v}"; let t = if s == "a" then "yes" else "no";"#, false),
    ("`==` with another", r#"let t = if v == v then "yes" else "no";"#, false),
    ("the same, by a `fn` with a type parameter", r#"let t = if alike(v, v) then "yes" else "no";"#, false),
    ("one of a list", r#"let t = if [v].contains(v) then "yes" else "no";"#, false),
];

/// Texts of `v`, a `Person`, in which nothing of the labelled part is: they are right with a label too.
const PLAIN: [(&str, &str); 7] = [
    ("another field", "let t = shown(v.name);"),
    ("how many", "let t = \"{[v].size}\";"),
    ("the first of two", "let t = second(v, 1);"),
    ("the second of two, the other way round", "let t = swapped(1, v);"),
    ("the default beside it", "let t = maybe(v);"),
    ("whether it is there", "let t = if people.get(1).is(Some(_)) then \"yes\" else \"no\";"),
    ("which variant it is", "let t = if Known(v).is(Nobody) then \"yes\" else \"no\";"),
];

/// Where the text goes. The reply of a rule takes it, and is shown to nobody but whoever called: no report says it.
const PLACES: [(&str, &str, &str); 5] = [
    ("a key of a state", "", "flags[t] = 1;"),
    ("a line", "", "out.line(t);"),
    ("the data of an error", "", "fail Told(t);"),
    ("a state", "", "last = t;"),
    ("a reply", " -> Text", "last = \"done\"; return t;"),
];

fn program(label: &str, part: &str, text: &str, (_, result, place): (&str, &str, &str)) -> String {
    let rest = format!("{text}\n  {place}");
    let body = match part.split_once("REST") {
        Some((before, behind)) if result.is_empty() => format!("{before}{rest}{behind}"),
        Some((before, behind)) => format!("{before}{rest}{behind}\n  return \"\";"),
        None => format!("{part}\n  {rest}"),
    };
    let body = format!("let p = Person(\"ana\", mail: mail);\n  {body}");
    let rule = format!(
        "@uses(out.write, people.read, people.write, last.write, flags.write)\nrule go(L mail: Text){result} = {{\n  {body}\n}}\n"
    );
    let errors = if part.contains("refuses") { ERRORS } else { "" };
    let tagged = if text.contains("tagged(") { TAGGED } else { "" };
    format!("{HEAD}{errors}{tagged}{rule}").replace("L ", &format!("{label} "))
}

/// The codes it is refused with, or all that is said of a call of `go` but for what the row itself puts into `people`.
fn told(dir: &Path, source: &str) -> Result<String, Vec<String>> {
    std::fs::write(dir.join("m.slg"), source).unwrap();
    let project = Project::open(dir).unwrap_or_else(|s| panic!("{:?}\n{source}", s.errors()));
    if let Err(stopped) = project.check(&Overlay::new()) {
        return Err(stopped.errors().iter().map(|d| format!("{}: {}", d.code, d.message)).collect());
    }
    let line = Line { text: format!("go(\"{PLANTED}\");"), module: Some("m".into()), statements: 1 };
    let ran = run(&project, &[line], Config::default()).unwrap_or_else(|e| panic!("{e:?}\n{source}"));
    let did = ran.did.iter().map(|d| {
        let changed: Vec<_> = d.changed.iter().filter(|c| !c.starts_with("people[")).collect();
        format!("{:?} {:?} {changed:?} {}", d.answer, d.why, d.step.replace(&format!("go(\"{PLANTED}\")"), ""))
    });
    Ok(did.collect::<Vec<_>>().join("\n") + &format!("{:?}", ran.stopped))
}

/// What a row comes to.
enum Row {
    /// It is no program, label or not: what a `try_call` came to stands for no type parameter, and a lambda that is kept
    /// reads no `var`.
    None,
    Right,
    Wrong(Vec<String>),
}

fn row(dir: &Path, part: &str, text: (&str, bool), place: (&str, &str, &str)) -> Row {
    let mut out = Vec::new();
    match told(dir, &program("", part, text.0, place)) {
        Err(codes) if matches!(&codes[..], [one] if one.ends_with("` stands for data") || one.starts_with("E-PLACE-CAPTURE")) =>
        {
            return Row::None;
        }
        Err(codes) => out.push(format!("no label: {codes:?}")),
        Ok(said) if said.contains(PLANTED) != text.1 => out.push(format!("no label: {said}")),
        Ok(_) => {}
    }
    let labels = if part.contains("refuses") { &["@pii"][..] } else { &["@pii", "@secret"] };
    for label in labels {
        match told(dir, &program(label, part, text.0, place)) {
            Err(codes) if codes.iter().all(|c| c.starts_with("E-LABEL-FLOW: ")) => {}
            Err(codes) => out.push(format!("{label}: {codes:?}")),
            Ok(said) if said.contains(PLANTED) => out.push(format!("{label}: comes out: {said}")),
            Ok(_) if place.0 == "a reply" => {}
            Ok(said) => out.push(format!("{label}: is not refused: {said}")),
        }
    }
    if out.is_empty() { Row::Right } else { Row::Wrong(out) }
}

/// Every part with every text, each at the next of the places. `TEXTS=all` asks each at every place, and takes five times
/// as long.
#[test]
fn a_text_has_the_labels_of_all_that_is_in_the_value() {
    let cells = (0..).zip(&PARTS).flat_map(|(i, part)| (0..).zip(&TEXTS).map(move |(j, text)| (i + j, part, text)));
    let places = if std::env::var("TEXTS").is_ok_and(|all| all == "all") { PLACES.len() } else { 1 };
    let cells: Vec<(usize, _, _)> =
        cells.flat_map(|(at, part, text)| (at..at + places).map(move |at| (at, part, text))).collect();
    let (next, none) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let work = |n: usize| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("texts-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        let mut out = Vec::new();
        while let Some((at, part, text)) = cells.get(next.fetch_add(1, Ordering::Relaxed)) {
            let place = PLACES[at % PLACES.len()];
            match row(&dir, part.1, (text.1, text.2), place) {
                Row::None => {
                    none.fetch_add(1, Ordering::Relaxed);
                }
                Row::Right => {}
                Row::Wrong(all) => {
                    let name = format!("{}, {}, to {}", part.0, text.0, place.0);
                    out.extend(all.into_iter().map(|w| format!("{name}: {w}")));
                }
            }
        }
        out
    };
    let workers = std::thread::available_parallelism().map_or(2, usize::from).min(8);
    let wrong: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = (0..workers).map(|n| s.spawn(move || work(n))).collect();
        all.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} wrong answers in {} rows:\n{}", wrong.len(), cells.len(), wrong.join("\n"));
    let none = none.into_inner();
    assert!(none * 10 < cells.len(), "{none} of {} rows are no program", cells.len());
}

#[test]
fn a_text_without_the_labelled_part_goes_anywhere() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("texts-plain");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in PLAIN {
        for place in PLACES {
            for label in ["@pii", "@secret", ""] {
                let said = told(&dir, &program(label, "let v = p;", text, place));
                let is_right = said.as_ref().is_ok_and(|said| !said.contains(PLANTED));
                assert!(is_right, "{name}, to {}, with `{label}`: {said:?}", place.0);
            }
        }
    }
}
