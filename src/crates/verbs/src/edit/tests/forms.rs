//! Each thing a request can ask for, on one small program, and what it gives.

use crate::edit::{Current, Refused, Request, propose};
use crate::{Overlay, Project};
use spec_lang_wire::{Json, shown};
use std::path::{Path, PathBuf};

const MODEL: &str = "\
// shop.model: what is sold.

pub type Item = Int where self > 0;
pub type Kind = Book | Toy(age: Int);
pub type Line(item: Item, kind: Kind = Book, count: Int = 1);
pub type Shelf = Low | High;
";

const STOCK: &str = "\
use shop.model.Item;
use shop.model.Kind;
use shop.model.Line;

state free: Map[Item, Int];

// The only way out.
@why(\"what is reserved is not sold twice\")
@uses(free.write)
@guard(item in free else NoItem, free[item] > 0 else SoldOut)
pub rule reserve(item: Item) -> Int = {
  let left = free[item] - 1;
  // One less.
  free[item] = left; // now
  return left;
}

@cases(1 -> 2, 2 -> 4)
fn twice(n: Int) -> Int = n * 2;

fn size(line: Line) -> Int = match line.kind {
  Book => line.count;
  Toy(age) => twice(age);
}

@given(free -> Map(1 -> 2))
test one_is_left = {
  reserve(1) -> 1;
  assert free[1] == 1 and size(Line(1, count: 3)) == 3;
}
";

const LAWS: &str = "\
use shop.stock;

law never_negative(t: Trace[stock.reserve], item: Int) =
  t.states.all(s => item in s.free implies s.free[item] >= 0)
  and t.steps.all(s => s.event.item > 0);
";

fn project(name: &str) -> Project {
    project_of(name, &[("model", MODEL), ("stock", STOCK), ("laws", LAWS)])
}

fn project_of(name: &str, files: &[(&str, &str)]) -> Project {
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let target = target.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let dir = target.join(format!("tmp/edit-form-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop")).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(format!("shop/{file}.slg")), text).unwrap();
    }
    Project::open(&dir).unwrap()
}

fn request(json: &str) -> Request {
    let json = Json::parse(json).unwrap_or_else(|e| panic!("{e}: {json}"));
    Request::read(json.as_obj().unwrap()).unwrap_or_else(|e| panic!("{e}: {json}"))
}

/// The lines a request takes out of the files and puts into them, as a patch shows them.
fn change(project: &Project, json: &str) -> Result<String, Refused> {
    let proposal = propose(project, &Overlay::new(), &request(json))?;
    let mut out = String::new();
    for (path, new) in &proposal.edits {
        let old = project.on_disk(path).cloned().unwrap_or_default();
        let new = new.clone().unwrap_or_default();
        let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        let same = |a: &mut dyn Iterator<Item = (&&str, &&str)>| a.take_while(|(x, y)| x == y).count();
        let head = same(&mut old.iter().zip(&new));
        let tail = same(&mut old[head..].iter().rev().zip(new[head..].iter().rev()));
        out += &format!("{}\n", shown(path));
        old[head..old.len() - tail].iter().for_each(|l| out += &format!("-{l}\n"));
        new[head..new.len() - tail].iter().for_each(|l| out += &format!("+{l}\n"));
    }
    Ok(out)
}

/// Each request and what it changes.
fn all(name: &str, rows: &[(&str, &str)]) {
    let project = project(name);
    for (json, want) in rows {
        let got = change(&project, json).unwrap_or_else(|e| panic!("{json}\n{:#?}", e.errors));
        assert_eq!(got, *want, "{json}");
    }
}

/// Each request and why it is refused.
fn none(name: &str, rows: &[(&str, &str)]) {
    let project = project(name);
    for (json, want) in rows {
        let Err(refused) = change(&project, json) else { panic!("accepted: {json}") };
        let got: Vec<String> = refused.errors.iter().map(|d| format!("{}: {}", d.code, d.message)).collect();
        assert_eq!(got, [*want], "{json}");
    }
}

#[test]
fn a_part_is_replaced_where_it_stands() {
    all(
        "replace",
        &[
            (
                r#"{"edits":[{"op":"replace","target":"stock.reserve","at":"guard[1]","with":"free[item] >= 1 else SoldOut"}]}"#,
                "shop/stock.slg\n-@guard(item in free else NoItem, free[item] > 0 else SoldOut)\n+@guard(item in free else NoItem, free[item] >= 1 else SoldOut)\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"body.stmt[0]","with":"let left=free[item]-2;"}]}"#,
                "shop/stock.slg\n-  let left = free[item] - 1;\n+  let left = free[item] - 2;\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"twice","at":"case[0]","with":"0 -> 0, 1 -> 2"}]}"#,
                "shop/stock.slg\n-@cases(1 -> 2, 2 -> 4)\n+@cases(0 -> 0, 1 -> 2, 2 -> 4)\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"size","at":"body.arm[0]","with":"Book => 1;"}]}"#,
                "shop/stock.slg\n-  Book => line.count;\n+  Book => 1;\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"twice","at":"body","with":"n + n"}]}"#,
                "shop/stock.slg\n-fn twice(n: Int) -> Int = n * 2;\n+fn twice(n: Int) -> Int = n + n;\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"model.Line","at":"param[count]","with":"count: Int = 2"}]}"#,
                "shop/model.slg\n-pub type Line(item: Item, kind: Kind = Book, count: Int = 1);\n+pub type Line(item: Item, kind: Kind = Book, count: Int = 2);\n",
            ),
            // A part by its own words, however they are laid out.
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"return left","with":"return 0;"}]}"#,
                "shop/stock.slg\n-  return left;\n+  return 0;\n",
            ),
        ],
    );
}

#[test]
fn a_text_without_a_place_goes_where_its_like_is() {
    all(
        "whole",
        &[
            (
                r#"{"edits":[{"op":"replace","target":"twice","with":"fn twice(n: Int) -> Int = n + n;"}]}"#,
                "shop/stock.slg\n-@cases(1 -> 2, 2 -> 4)\n-fn twice(n: Int) -> Int = n * 2;\n+fn twice(n: Int) -> Int = n + n;\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","with":"@why(\"one is one\")"}]}"#,
                "shop/stock.slg\n-@why(\"what is reserved is not sold twice\")\n+@why(\"one is one\")\n",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"twice","with":"@why(\"two of them\")"}]}"#,
                "shop/stock.slg\n+@why(\"two of them\")\n",
            ),
            // A new guard refuses only what the others let through.
            (
                r#"{"edits":[{"op":"add","target":"reserve","with":"@guard(item < 9 else TooFar)"}]}"#,
                "shop/stock.slg\n+@guard(item < 9 else TooFar)\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"reserve","with":"if item == 7 { return 0; }"}]}"#,
                "shop/stock.slg\n+  if item == 7 { return 0; }\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"shop.model","with":"pub type Size = Int;"}]}"#,
                "shop/model.slg\n+pub type Size = Int;\n",
            ),
            (
                r#"{"edits":[{"op":"create","target":"shop.sizes","with":"pub type  Size=Int;"}]}"#,
                "shop/sizes.slg\n+pub type Size = Int;\n",
            ),
        ],
    );
}

#[test]
fn a_declaration_brings_its_helpers_and_the_names_they_need() {
    let project = project("helper");
    let asked = r#"{"edits":[{"op":"replace","target":"twice","with":"use shop.model.Shelf;\nfn two(k: Shelf) -> Int = 2;\nfn twice(n: Int) -> Int = n * two(Low);"}]}"#;
    let proposal = propose(&project, &Overlay::new(), &request(asked)).unwrap();
    let text = proposal.edits[Path::new("shop/stock.slg")].clone().unwrap();
    let want = STOCK.replace("use shop.model.Line;\n", "use shop.model.Line;\nuse shop.model.Shelf;\n").replace(
        "@cases(1 -> 2, 2 -> 4)\nfn twice(n: Int) -> Int = n * 2;",
        "fn two(k: Shelf) -> Int = 2;\nfn twice(n: Int) -> Int = n * two(Low);",
    );
    assert_eq!(text, want);
}

#[test]
fn something_new_goes_beside_what_is_named() {
    all(
        "add",
        &[
            (
                r#"{"edits":[{"op":"add","target":"reserve","before":"guard[0]","with":"item > 0 else Bad"}]}"#,
                "shop/stock.slg\n-@guard(item in free else NoItem, free[item] > 0 else SoldOut)\n+@guard(item > 0 else Bad, item in free else NoItem, free[item] > 0 else SoldOut)\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"twice","at":"case","with":"3 -> 6"}]}"#,
                "shop/stock.slg\n-@cases(1 -> 2, 2 -> 4)\n+@cases(1 -> 2, 2 -> 4, 3 -> 6)\n",
            ),
            // It has no such note yet.
            (
                r#"{"edits":[{"op":"add","target":"size","at":"case","with":"Line(1) -> 1"}]}"#,
                "shop/stock.slg\n+@cases(Line(1) -> 1)\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"reserve","after":"body.stmt[1]","with":"let gone = 1;"}]}"#,
                "shop/stock.slg\n+  let gone = 1;\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"reserve","before":"free[item] = left;","with":"let gone = 1;"}]}"#,
                "shop/stock.slg\n+  let gone = 1;\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"one_is_left","at":"body","with":"reserve(1) -> 0;"}]}"#,
                "shop/stock.slg\n+  reserve(1) -> 0;\n",
            ),
            (
                r#"{"edits":[{"op":"add","target":"shop.model","after":"Item","with":"pub type Size = Int;"}]}"#,
                "shop/model.slg\n+pub type Size = Int;\n",
            ),
        ],
    );
}

#[test]
fn what_goes_takes_its_comma_and_its_comments_with_it() {
    all(
        "remove",
        &[
            (
                r#"{"edits":[{"op":"remove","target":"reserve","at":"guard[0]"}]}"#,
                "shop/stock.slg\n-@guard(item in free else NoItem, free[item] > 0 else SoldOut)\n+@guard(free[item] > 0 else SoldOut)\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"reserve","at":"guard[1]"},{"op":"remove","target":"reserve","at":"guard[0]"}]}"#,
                "shop/stock.slg\n-@guard(item in free else NoItem, free[item] > 0 else SoldOut)\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"reserve","at":"body.stmt[1]"}]}"#,
                "shop/stock.slg\n-  // One less.\n-  free[item] = left; // now\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"twice","at":"@cases"}]}"#,
                "shop/stock.slg\n-@cases(1 -> 2, 2 -> 4)\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"shop.model.Line"}]}"#,
                "shop/model.slg\n-pub type Line(item: Item, kind: Kind = Book, count: Int = 1);\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"never_negative"}]}"#,
                "shop/laws.slg\n-use shop.stock;\n-\n-law never_negative(t: Trace[stock.reserve], item: Int) =\n-  t.states.all(s => item in s.free implies s.free[item] >= 0)\n-  and t.steps.all(s => s.event.item > 0);\n",
            ),
            (
                r#"{"edits":[{"op":"remove","target":"shop.stock","at":"use shop.model.Line;"}]}"#,
                "shop/stock.slg\n-use shop.model.Line;\n",
            ),
        ],
    );
}

#[test]
fn a_part_moves_with_what_is_said_about_it() {
    all(
        "shift",
        &[
            (
                r#"{"edits":[{"op":"move","target":"reserve","at":"guard[1]","before":"guard[0]"}]}"#,
                "shop/stock.slg\n-@guard(item in free else NoItem, free[item] > 0 else SoldOut)\n+@guard(free[item] > 0 else SoldOut, item in free else NoItem)\n",
            ),
            (
                r#"{"edits":[{"op":"move","target":"reserve","at":"body.stmt[1]","after":"body.stmt[2]"}]}"#,
                "shop/stock.slg\n-  // One less.\n-  free[item] = left; // now\n-  return left;\n+  return left;\n+  // One less.\n+  free[item] = left; // now\n",
            ),
            (
                r#"{"edits":[{"op":"move","target":"model.Item","after":"Kind"}]}"#,
                "shop/model.slg\n-pub type Item = Int where self > 0;\n-pub type Kind = Book | Toy(age: Int);\n+pub type Kind = Book | Toy(age: Int);\n+pub type Item = Int where self > 0;\n",
            ),
        ],
    );
}

/// What is said behind a note is about its one value, and goes where that goes.
/// Beside a member it would be a member itself, with another name.
#[test]
fn a_declaration_moves_among_its_like_only() {
    let text = "type Bits(low: Int) {\n  fn one() -> Int = 1;\n  fn two() -> Int = 2;\n}\n\nfn three() -> Int = 3;\n";
    let project = project_of("among", &[("bits", text)]);
    let moved = |target: &str, other: &str| {
        change(&project, &format!(r#"{{"edits":[{{"op":"move","target":"{target}","before":"{other}"}}]}}"#))
    };
    let why = |r: Result<String, Refused>| r.unwrap_err().errors[0].message.clone();
    let among = |other: &str| format!("it does not stand among the declarations that `{other}` stands among");
    assert!(why(moved("three", "one")).starts_with(&among("one")));
    assert!(why(moved("Bits.one", "three")).starts_with(&among("three")));
    let swapped = "shop/bits.slg\n-  fn one() -> Int = 1;\n-  fn two() -> Int = 2;\n+  fn two() -> Int = 2;\n+  fn one() -> Int = 1;\n";
    assert_eq!(moved("two", "Bits.one").unwrap_or_else(|e| panic!("{:#?}", e.errors)), swapped);
}

#[test]
fn the_only_value_of_a_note_takes_what_is_said_about_the_note() {
    let project = project("alone");
    let two = "@guard(item in free else NoItem) // first this\n@guard(free[item] > 0 else SoldOut)";
    let text = STOCK.replace("@guard(item in free else NoItem, free[item] > 0 else SoldOut)", two);
    let unwritten = Overlay::from([(PathBuf::from("shop/stock.slg"), Some(text))]);
    let asked = request(r#"{"edits":[{"op":"move","target":"reserve","at":"guard[0]","after":"guard[1]"}]}"#);
    let edits = propose(&project, &unwritten, &asked).unwrap().edits;
    let now = edits[Path::new("shop/stock.slg")].as_ref().unwrap();
    let want = "@guard(\n  free[item] > 0 else SoldOut,\n  item in free else NoItem, // first this\n)\n";
    assert!(now.contains(want), "{now}");
}

/// What is said behind a declaration stays behind it, whatever is said inside: on a line of its own it would be about
/// the declaration that comes next.
#[test]
fn what_is_said_behind_a_declaration_stays_on_its_line() {
    let two = "@cases(\n  1 -> 1, // the first\n)\npub fn one(n: Int) -> Int = n; // about one\n";
    let link = "@why(\"see https://example.com\") pub fn link() -> Text = \"https://example.com\"; // about link\n";
    let rest = "pub fn two(n: Int) -> Int = n;\n\npub fn three(n: Int) -> Int = n;\n";
    let project = project_of("behind", &[("said", &format!("{two}\n{link}\n{rest}"))]);
    for (target, said) in [("one", "= n; // about one\n"), ("link", "\"https://example.com\"; // about link\n")] {
        for place in [r#""before":"three""#, r#""after":"two""#, r#""after":"three""#] {
            let json = format!(r#"{{"edits":[{{"op":"move","target":"said.{target}",{place}}}]}}"#);
            let edits = propose(&project, &Overlay::new(), &request(&json)).unwrap().edits;
            let now = edits[Path::new("shop/said.slg")].as_ref().unwrap();
            assert!(now.contains(said), "{json}\n{now}");
        }
    }
}

const LOCKED: &str = "spec-lang.lock\n+{\n+  \"format\": 1,\n+  \"moves\": {\n+    \"NEW\": \"OLD\"\n+  }\n+}\n";

fn lock(old: &str, new: &str) -> String {
    LOCKED.replace("NEW", new).replace("OLD", old)
}

#[test]
fn another_name_reaches_every_word_that_means_it() {
    let state = "shop/laws.slg\n-  t.states.all(s => item in s.free implies s.free[item] >= 0)\n+  t.states.all(s => item in s.left_over implies s.left_over[item] >= 0)\n";
    let project = project("rename");
    let got = change(&project, r#"{"edits":[{"op":"rename","target":"stock.free","to":"left_over"}]}"#).unwrap();
    assert!(got.starts_with(state), "{got}");
    assert!(got.ends_with(&lock("shop.stock.free", "shop.stock.left_over")), "{got}");
    assert!(!got.lines().any(|l| l.starts_with('+') && l.contains("free[")), "{got}");
    all(
        "rename-bound",
        &[
            (
                r#"{"edits":[{"op":"rename","target":"Kind","at":"Toy","to":"Game"}]}"#,
                "shop/model.slg\n-pub type Kind = Book | Toy(age: Int);\n+pub type Kind = Book | Game(age: Int);\nshop/stock.slg\n-  Toy(age) => twice(age);\n+  Game(age) => twice(age);\n",
            ),
            (
                r#"{"edits":[{"op":"rename","target":"Line","at":"count","to":"many"}]}"#,
                "shop/model.slg\n-pub type Line(item: Item, kind: Kind = Book, count: Int = 1);\n+pub type Line(item: Item, kind: Kind = Book, many: Int = 1);\nshop/stock.slg\n-  Book => line.count;\n-  Toy(age) => twice(age);\n-}\n-\n-@given(free -> Map(1 -> 2))\n-test one_is_left = {\n-  reserve(1) -> 1;\n-  assert free[1] == 1 and size(Line(1, count: 3)) == 3;\n+  Book => line.many;\n+  Toy(age) => twice(age);\n+}\n+\n+@given(free -> Map(1 -> 2))\n+test one_is_left = {\n+  reserve(1) -> 1;\n+  assert free[1] == 1 and size(Line(1, many: 3)) == 3;\n",
            ),
            // A law reads the argument of a call by the parameter's name.
            (
                r#"{"edits":[{"op":"rename","target":"twice","at":"n","to":"x"}]}"#,
                "shop/stock.slg\n-fn twice(n: Int) -> Int = n * 2;\n+fn twice(x: Int) -> Int = x * 2;\n",
            ),
        ],
    );
    let got = change(&project, r#"{"edits":[{"op":"rename","target":"reserve","at":"item","to":"no"}]}"#).unwrap();
    assert!(got.contains("t.steps.all(s => s.event.no > 0);"), "{got}");
    // A hole's name is a label of its own.
    let got = change(
        &project,
        r#"{"edits":[{"op":"replace","target":"twice","at":"n * 2","with":"?twice"},{"op":"rename","target":"twice","to":"double"}]}"#,
    );
    assert!(got.unwrap().contains("+fn double(n: Int) -> Int = ?twice;"));
}

/// `Time` and `List[..]` in a type are those of the language, whatever else of the program has their names.
#[test]
fn another_name_leaves_a_type_of_the_language_as_it_is() {
    let text = "type Kind = Time | Place(at: List[Time]);\nfn later(n: Time) -> List[Time] = [n + 1s];\n";
    let project = project_of("rename-language", &[("kinds", text)]);
    let got = change(&project, r#"{"edits":[{"op":"rename","target":"Kind","at":"Time","to":"Hour"}]}"#).unwrap();
    let new = text.lines().next().unwrap().replace("= Time", "= Hour");
    assert!(got.contains(&format!("+{new}\n")) && !got.contains("later"), "{got}");
}

const KINDS: &str = "\
use vocab;

@allows(module)
kind answer[T](data: List[Field]) -> T {
  pub fn this(data) -> T = body;
  pub fn twice(data) -> List[T] = pair(body, b: body);
}

fn pair[T](a: T, b: T) -> List[T] = [a, b];
";

const USES: &str = "\
use errors;
use shop.kinds;

pub error Full(size: Int) = \"{size} is all there is\";

answer more(n: Int, by: Int = 1) -> Int = n + by;

test both = {
  assert more(1, by: 2) == 3 and more.twice(1, by: 2) == [3, 3];
  assert Full.cause(3) == \"3 is all there is\" and Full(size: 3).size == 3;
}
";

/// A use of a kind and each of its parts share one word for a field, and a template calls what its module has.
#[test]
fn a_use_of_a_kind_and_its_template_are_renamed_like_any_other_words() {
    let project = project_of("kinds", &[("kinds", KINDS), ("uses", USES)]);
    let new = |json: &str| {
        let got = change(&project, json).unwrap_or_else(|e| panic!("{json}\n{:#?}", e.errors));
        got.lines().filter_map(|l| l.strip_prefix('+')).filter(|l| l.contains("new")).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(
        new(r#"{"edits":[{"op":"rename","target":"more","at":"by","to":"new"}]}"#),
        "answer more(n: Int, new: Int = 1) -> Int = n + new;\n  \
         assert more(1, new: 2) == 3 and more.twice(1, new: 2) == [3, 3];"
    );
    assert_eq!(
        new(r#"{"edits":[{"op":"rename","target":"Full","at":"size","to":"new"}]}"#),
        "pub error Full(new: Int) = \"{new} is all there is\";\n  \
         assert Full.cause(3) == \"3 is all there is\" and Full(new: 3).new == 3;"
    );
    assert_eq!(
        new(r#"{"edits":[{"op":"rename","target":"kinds.pair","to":"new"}]}"#),
        "  pub fn twice(data) -> List[T] = new(body, b: body);\nfn new[T](a: T, b: T) -> List[T] = [a, b];\n    \
         \"shop.kinds.new\": \"shop.kinds.pair\""
    );
    let Err(refused) = change(&project, r#"{"edits":[{"op":"rename","target":"more.twice","to":"both"}]}"#) else {
        panic!("a part has another name in one use")
    };
    assert_eq!(refused.errors[0].message, "`more.twice` is what `answer more` stands for: change that, or the kind");
}

/// What a declaration was first called goes with it; one that is gone leaves its name to another.
#[test]
fn the_lock_file_knows_no_name_that_is_gone() {
    let project = project("lock");
    let renamed =
        propose(&project, &Overlay::new(), &request(r#"{"edits":[{"op":"rename","target":"Shelf","to":"Rack"}]}"#));
    let edits = renamed.unwrap().edits;
    let lock = |edits: &Overlay| edits[Path::new("spec-lang.lock")].clone().unwrap();
    assert!(lock(&edits).contains(r#""shop.model.Rack": "shop.model.Shelf""#));
    let removed = propose(&project, &edits, &request(r#"{"edits":[{"op":"remove","target":"Rack"}]}"#)).unwrap().edits;
    assert!(!lock(&removed).contains("Rack"), "{}", lock(&removed));
    // Named back, it is what it was.
    let back = propose(&project, &edits, &request(r#"{"edits":[{"op":"rename","target":"Rack","to":"Shelf"}]}"#))
        .unwrap()
        .edits;
    assert_eq!(back.keys().collect::<Vec<_>>(), [Path::new("spec-lang.lock")]);
    assert!(!lock(&back).contains("Shelf"));
}

#[test]
fn a_declaration_finds_what_it_names_in_another_module_and_is_found_there() {
    let project = project("move");
    let asked = r#"{"edits":[{"op":"move","target":"twice","to":"shop.math"},{"op":"move","target":"size","to":"shop.math"},{"op":"replace","target":"size","with":"@why(\"how many\") pub fn size(line: Line) -> Int = twice(line.count);"}]}"#;
    let got = change(&project, asked).unwrap();
    let math = "\
shop/math.slg
+use shop.model.Kind;
+use shop.model.Line;
+
+@cases(1 -> 2, 2 -> 4)
+fn twice(n: Int) -> Int = n * 2;
+
+@why(\"how many\")
+pub fn size(line: Line) -> Int = twice(line.count);
";
    // `Kind` came with the text that moved, which the replacement does without: a lint says so.
    assert!(got.starts_with(math), "{got}");
    assert!(got.contains("\n+use shop.math.size;\n"), "{got}");
}

#[test]
fn a_type_takes_its_members_along() {
    let text = "\
pub type Pack(n: Int) {
  pub fn twice(p: Pack) -> Int = p.n * 2;
  pub fn four(p: Pack) -> Int = p.twice() * 2;
}

pub fn eight(p: Pack) -> Int = p.four() * 2;
";
    let project = project_of("members", &[("packs", text)]);
    let got = change(&project, r#"{"edits":[{"op":"move","target":"Pack","to":"shop.math"}]}"#).unwrap();
    assert!(got.starts_with("shop/math.slg\n+pub type Pack(n: Int) {\n"), "{got}");
    assert!(got.contains("\n+use shop.math.Pack;\n"), "{got}");
}

/// Which pretend answers hangs on what stands beside its handler, so a move that would change it is none.
#[test]
fn a_handler_and_the_pretend_that_answers_for_it_go_together() {
    let bell = "\
@uses(bell.write)
handler bell {
  @uses(bell.write)
  rule ring();
}

handler Quiet() = {
  bell.ring() -> ();
}

handler Late(by: Int) = {
  bell.ring() -> ();
}

@uses(bell.write)
pub rule call() = {
  bell.ring();
}
";
    let project = project_of("words", &[("bell", bell)]);
    let went = |targets: &[&str]| {
        let edits: Vec<String> =
            targets.iter().map(|t| format!(r#"{{"op":"move","target":"{t}","to":"shop.far"}}"#)).collect();
        change(&project, &format!(r#"{{"edits":[{}]}}"#, edits.join(",")))
            .map_err(|e| e.errors.iter().map(|d| format!("{}: {}", d.code, d.message)).collect::<Vec<_>>())
    };
    let stays =
        "E-EDIT: tests run `shop.bell.Quiet` for `shop.bell.bell` because it stands beside it: they go together";
    assert_eq!(went(&["Quiet"]), Err(vec![stays.to_string()]));
    assert_eq!(went(&["bell.bell"]), Err(vec![stays.to_string()]));
    assert!(went(&["Late"]).is_ok_and(|text| text.contains("+handler Late(by: Int) = {")));
    // Whoever stays or goes without the handler finds it by its name, in a `@uses` too.
    let far = went(&["bell.bell", "Quiet"]).unwrap();
    assert!(far.contains("+use shop.far.bell;") && far.contains("+handler bell {"), "{far}");
    let far = went(&["call"]).unwrap();
    assert!(far.contains("+use shop.bell.bell;\n+\n+@uses(bell.write)\n+pub rule call() = {"), "{far}");
}

#[test]
fn what_cannot_be_done_says_why() {
    none(
        "refused",
        &[
            (
                r#"{"edits":[{"op":"remove","target":"reserv"}]}"#,
                "E-EDIT: `reserv` names no declaration and no module of this program; the nearest is `reserve`",
            ),
            (r#"{"edits":[{"op":"remove","target":"reserve","at":"guard[2]"}]}"#, "E-EDIT: no part `guard[2]` in it"),
            (
                r#"{"edits":[{"op":"remove","target":"reserve","at":"body"}]}"#,
                "E-EDIT: a declaration keeps its body: replace it, or remove the declaration",
            ),
            (
                r#"{"edits":[{"op":"add","target":"reserve","at":"case[0]","with":"1 -> 2"}]}"#,
                "E-EDIT: it has no row `case[0]` to add to; it has `guard`, `param`, `body`",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"twice","with":"fn thrice(n: Int) -> Int = n * 3;"}]}"#,
                "E-EDIT: the text declares `thrice`, not `twice`: `rename` gives it another name, `remove` and `add` make another declaration",
            ),
            (
                r#"{"edits":[{"op":"add","target":"twice","with":"let x = 1;"}]}"#,
                "E-EDIT: its body is no block, so no statement goes into it: replace `body`",
            ),
            (
                r#"{"edits":[{"op":"add","target":"twice","with":"fn thrice(n: Int) -> Int = n * 3;"}]}"#,
                "E-EDIT: a declaration goes into a module: `target` shop.stock, `after` twice",
            ),
            (
                r#"{"edits":[{"op":"create","target":"shop.stock","with":"fn f() -> Int = 1;"}]}"#,
                "E-EDIT: there is a module `shop.stock`: `add` puts something in it",
            ),
            (r#"{"edits":[{"op":"rename","target":"reserve","to":"9lives"}]}"#, "E-EDIT: `9lives` is no name"),
            (
                r#"{"edits":[{"op":"rename","target":"reserve","at":"nothing","to":"x"}]}"#,
                "E-EDIT: it binds no `nothing`",
            ),
            (r#"{"edits":[{"op":"rename","target":"size","to":"twice"}]}"#, "E-NAME-AMBIG: `twice` is declared twice"),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"guard[0]","with":"true else A"},{"op":"remove","target":"reserve","at":"@guard"}]}"#,
                "E-EDIT: edits[0] and edits[1] change the same text",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"body.stmt[0]","with":"let left = ;"}]}"#,
                "E-PARSE: expected an expression, found `;`",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"body.stmt[0]","with":"} rule x() = {"}]}"#,
                "E-PARSE: expected an expression, found `}`",
            ),
            (
                r#"{"edits":[{"op":"replace","target":"reserve","at":"@why","with":"  // nothing"}]}"#,
                "E-PARSE: expected something to put there, found nothing",
            ),
        ],
    );
}

/// The request that comes with the refusal does what was meant.
#[test]
fn a_text_of_nothing_is_answered_with_the_edit_that_takes_out() {
    let project = project("nothing");
    let asked = |json: &str| change(&project, json).unwrap_err();
    let refused = asked(
        r#"{"edits":[{"op":"replace","target":"reserve","at":"return left;","with":" "},{"op":"rename","target":"Kind","to":"Sort"}]}"#,
    );
    assert_eq!(refused.errors[0].message, "`with` has no text: `remove` takes `return left;` out");
    let instead = refused.instead.unwrap().json();
    assert_eq!(
        Json::from(instead.clone()),
        Json::parse(r#"{"edits":[{"op":"remove","target":"reserve","at":"return left;"},{"op":"rename","target":"Kind","to":"Sort"}]}"#)
            .unwrap()
    );
    let done = propose(&project, &Overlay::new(), &Request::read(&instead).unwrap()).unwrap();
    assert!(!done.edits[Path::new("shop/stock.slg")].as_ref().unwrap().contains("return left"));
    // Nothing to put anywhere, and a body that cannot go: there is no such request.
    for none in [
        r#"{"edits":[{"op":"add","target":"reserve","with":""}]}"#,
        r#"{"edits":[{"op":"replace","target":"reserve","at":"body","with":""}]}"#,
    ] {
        let refused = asked(none);
        assert_eq!((refused.errors[0].message.as_str(), refused.instead), ("`with` has no text", None));
    }
}

#[test]
fn an_edit_of_what_has_changed_gets_the_text_as_it_is() {
    let project = project("stale");
    let handle = |name: &str| {
        let refused =
            change(&project, &format!(r#"{{"edits":[{{"op":"remove","target":"{name}","base":"w:0000"}}]}}"#))
                .unwrap_err();
        assert_eq!(refused.errors[0].code, "E-STALE");
        refused.current[0].clone()
    };
    let Current { decl, handle: now, text } = handle("twice");
    assert_eq!(
        (decl.as_str(), text.as_str()),
        ("shop.stock.twice", "@cases(1 -> 2, 2 -> 4)\nfn twice(n: Int) -> Int = n * 2;")
    );
    let edit = |base: &str, reads: &str| {
        let json = format!(
            r#"{{"edits":[{{"op":"replace","target":"twice","at":"body","with":"n","base":"{base}"}}],"reads":{{{reads}}}}}"#
        );
        change(&project, &json).map_err(|r| (r.errors[0].message.clone(), r.current.len()))
    };
    assert!(edit(&now.to_string(), "").is_ok());
    // What it says, by any of its hashes; what it went by besides, by its interface.
    let loaded = project.load(&Overlay::new()).unwrap();
    let entry = |name: &str| loaded.index().by_name(name).unwrap();
    let (body, iface) = (entry("shop.stock.twice").handle(), entry("shop.stock.reserve").iface_handle());
    assert!(edit(&body.to_string(), &format!(r#""reserve":"{iface}""#)).is_ok());
    assert_eq!(
        edit(&body.to_string(), r#""reserve":"i:00000""#),
        Err(("`shop.stock.reserve` changed since it was read as `i:00000`".into(), 1))
    );
    assert!(edit("twice", "").unwrap_err().0.contains("not a handle"));
}
