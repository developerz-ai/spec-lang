//! What an editor shows of a program for whoever reads it: folds, colours, hints, who calls whom.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use spec_lang_wire::Json;
use support::{Editor, get, range};

const MODEL: &str = "\
pub type Title = Text where self.size <= 200;
pub type Status = Open | Done(by: Text);
pub type Task(no: Int, title: Title, status: Status = Open);
";

const BOARD: &str = "\
use todo.model.Status;
use todo.model.Task;
use todo.model.Title;
use cli;

// The board,
// in two lines.
state tasks: Map[Int, Task];
const most: Int = 100;

@why(\"a number is given once\")
@uses(tasks[no].write)
@guard(not (no in tasks) else Taken)
pub rule add(no: Int, title: Title) = {
  let task = Task(no, title: title);
  let known = tasks.keys;
  var seen = known.size;
  seen = seen + 1;
  if seen > 0 { tasks[no] = task; }
}

rule finish(no: Int, who: Text) = {
  let task = tasks[no] else fail NoTask;
  if is_open(task) {
    tasks[no].status = Done(who);
  } else {
    fail Closed;
  }
}

fn is_open(task: Task) -> Bool =
  task.status == Open;

test finishes = {
  add(1, \"milk\");
  finish(1, \"ana\");
  assert not is_open(tasks[1]);
}

rule tell() = {
  out.line(\"{tasks.size} of {most}\");
}
";

const LAWS: &str = "\
use todo.board;

law numbers_fit(t: Trace[board.add]) = t.states.all(w => w.tasks.keys.all(n => w.tasks[n].no == n));
";

const BOARD_AT: &str = "src/todo/board.slg";
const LAWS_AT: &str = "src/todo/laws.slg";
const FILES: [(&str, &str); 3] = [("src/todo/model.slg", MODEL), (BOARD_AT, BOARD), (LAWS_AT, LAWS)];

/// The board, open and without a mistake.
fn board(name: &str) -> Editor {
    let mut e = Editor::open_on(name, &FILES);
    e.open(BOARD_AT);
    e.shows(BOARD_AT, &[]);
    e
}

fn of(e: &mut Editor, method: &str, more: &str) -> Json {
    let doc = format!(r#"{{"textDocument":{{"uri":"{}"}}{more}}}"#, e.uri(BOARD_AT));
    e.ask(method, &doc).unwrap()
}

fn all(json: &Json) -> &[Json] {
    json.as_arr().unwrap()
}

fn text<'a>(json: &'a Json, path: &str) -> &'a str {
    get(json, path).as_str().unwrap()
}

/// The line, from 0, of the board that begins so.
fn line(begins: &str) -> usize {
    BOARD.lines().position(|l| l.starts_with(begins)).unwrap()
}

#[test]
fn a_text_folds_where_something_closes_and_keeps_that_in_sight() {
    let mut e = board("folds");
    let folds = |e: &mut Editor| -> Vec<String> {
        let found = of(e, "textDocument/foldingRange", "");
        let one = |f: &Json| {
            let kind = f.get("kind").and_then(Json::as_str).map(|k| format!(" {k}")).unwrap_or_default();
            format!("{}-{}{kind}", get(f, "startLine"), get(f, "endLine"))
        };
        all(&found).iter().map(one).collect()
    };
    let add = line("pub rule add");
    let finish = line("rule finish");
    let is_open = line("fn is_open");
    let want = [
        "0-3 imports".to_string(),
        "5-6 comment".to_string(),
        format!("{add}-{}", add + 5),
        format!("{finish}-{}", finish + 6),
        // `if` up to its `else`, and that up to its end.
        format!("{}-{}", finish + 2, finish + 3),
        format!("{}-{}", finish + 4, finish + 5),
        format!("{is_open}-{}", is_open + 1),
        format!("{}-{}", line("test finishes"), line("test finishes") + 3),
        format!("{}-{}", line("rule tell"), line("rule tell") + 1),
    ];
    assert_eq!(folds(&mut e), want);
    // One that does not parse, a list over lines, and a region.
    e.change(BOARD_AT, "// #region a\nfn f() = [\n  1,\n];\n// #endregion\nfn g( = {\n  1\n}\n");
    assert_eq!(folds(&mut e), ["0-4 region", "1-2", "5-6"]);
}

#[test]
fn a_selection_grows_from_the_word_to_the_file() {
    let mut e = board("selection");
    let place = e.at(BOARD_AT, "tasks[no].sta|tus = Done", "");
    let at = place.split_once("\"position\":").unwrap().1.trim_end_matches('}').to_string() + "}";
    let found = of(&mut e, "textDocument/selectionRange", &format!(r#","positions":[{at}]"#));
    let mut grown = Vec::new();
    let mut next = all(&found).first();
    while let Some(range) = next {
        let r = get(range, "range");
        let byte = |end: &str| {
            let number = |key: &str| usize::try_from(get(r, &format!("{end}/{key}")).as_int().unwrap()).unwrap();
            BOARD.split_inclusive('\n').take(number("line")).map(str::len).sum::<usize>() + number("character")
        };
        grown.push(&BOARD[byte("start")..byte("end")]);
        next = range.get("parent");
    }
    let narrow = ["status", "tasks[no].status", "tasks[no].status = Done(who);"];
    assert_eq!(grown[..3], narrow, "{grown:?}");
    assert!(grown[3].starts_with("{\n    tasks[no]") && grown[3].ends_with("  }"), "{:?}", grown[3]);
    assert!(grown[4].starts_with("if is_open") && grown[4].ends_with("  }"), "{:?}", grown[4]);
    assert_eq!(grown.last(), Some(&BOARD));
}

#[test]
fn a_use_leads_to_its_file() {
    let mut e = board("links");
    let found = of(&mut e, "textDocument/documentLink", "");
    let links: Vec<String> =
        all(&found).iter().map(|l| format!("{} {}", range(get(l, "range")), text(l, "target"))).collect();
    let model = e.uri("src/todo/model.slg");
    let own = [format!("0:4-0:21 {model}"), format!("1:4-1:19 {model}"), format!("2:4-2:20 {model}")];
    assert_eq!(links[..3], own);
    // A library that is read from a directory has a file too.
    assert!(links[3].starts_with("3:4-3:7 ") && links[3].ends_with("/libs/cli/vocab.slg"), "{links:?}");
    assert_eq!(links.len(), 4);
}

#[test]
fn the_uses_of_a_word_are_marked_and_which_of_them_write() {
    let mut e = board("marks");
    let mut marks = |mark: &str| {
        let place = e.at(BOARD_AT, mark, "");
        let found = e.ask("textDocument/documentHighlight", &place).unwrap();
        let kinds = |k: &str| match k {
            "3" => "write",
            _ => "read",
        };
        let one = |h: &Json| format!("{} {}", range(get(h, "range")), kinds(&get(h, "kind").to_string()));
        all(&found).iter().map(one).collect::<Vec<_>>()
    };
    let add = line("pub rule add");
    let want = [
        format!("{}:6-{}:10 write", add + 3, add + 3),
        format!("{}:2-{}:6 write", add + 4, add + 4),
        format!("{}:9-{}:13 read", add + 4, add + 4),
        format!("{}:5-{}:9 read", add + 5, add + 5),
    ];
    assert_eq!(marks("var se|en"), want);
    let tasks = marks("state ta|sks");
    assert_eq!(tasks.iter().filter(|m| m.ends_with("write")).count(), 3, "{tasks:?}");
}

/// Each word with what it is, as an editor puts the five numbers together.
fn colours(e: &mut Editor) -> Vec<String> {
    let found = of(e, "textDocument/semanticTokens/full", "");
    let numbers: Vec<usize> =
        all(get(&found, "data")).iter().map(|n| usize::try_from(n.as_int().unwrap()).unwrap()).collect();
    let types = ["namespace", "type", "variant", "variable", "parameter", "property", "function", "method"];
    let bits = ["declared", "readonly", "static", "writes", "library"];
    let (mut at, mut column, mut out) = (0, 0, Vec::new());
    let lines: Vec<String> = e.docs[BOARD_AT].lines().map(str::to_string).collect();
    for five in numbers.chunks(5) {
        let [down, right, len, kind, set] = five else { panic!("{five:?}") };
        column = if *down == 0 { column + right } else { *right };
        at += down;
        let word = &lines[at][column..column + len];
        let set: Vec<&str> = bits.iter().enumerate().filter(|(i, _)| set & (1 << i) != 0).map(|(_, b)| *b).collect();
        out.push(format!("{at} {word} {}", [&[types[*kind]], &set[..]].concat().join(" ")));
    }
    out
}

#[test]
fn a_name_has_the_colour_of_what_it_means() {
    let mut e = board("colours");
    let found = colours(&mut e);
    let has = |line: usize, what: &str| {
        let what = format!("{line} {what}");
        assert!(found.contains(&what), "{what:?} in {found:#?}");
    };
    let add = line("pub rule add");
    has(0, "todo.model namespace");
    has(7, "tasks variable declared static");
    has(8, "most variable declared readonly");
    has(add, "add function declared writes");
    has(add, "title parameter declared readonly");
    has(add, "Title type");
    has(add + 1, "task variable declared readonly");
    has(add + 1, "no parameter readonly");
    has(add + 2, "keys property readonly library");
    has(add + 3, "seen variable declared");
    has(add + 4, "seen variable writes");
    has(add + 5, "tasks variable static writes");
    has(line("  if is_open"), "is_open function");
    has(line("    tasks[no].status"), "Done variant readonly");
    has(line("  task.status"), "status property readonly");
    // Each word once, in the order of the text.
    let lines: Vec<usize> = found.iter().map(|c| c.split_once(' ').unwrap().0.parse().unwrap()).collect();
    assert!(lines.is_sorted());

    // While one line is wrong the others keep theirs, where they stand now.
    let broken = BOARD.replace("  let known = tasks.keys;\n", "  let known = ;\n\n");
    e.change(BOARD_AT, &broken);
    let found = colours(&mut e);
    let moved = format!("{} finish function declared writes", line("rule finish") + 1);
    assert!(found.contains(&moved), "{moved:?} in {found:#?}");
    let left: Vec<&String> = found.iter().filter(|c| c.starts_with(&format!("{} ", add + 2))).collect();
    assert_eq!(left, [&format!("{} known variable declared readonly", add + 2)]);
}

#[test]
fn a_hint_says_what_the_line_leaves_out() {
    let mut e = board("hints");
    let mut hints = |from: usize, to: usize| {
        let place = |line: usize| format!(r#"{{"line":{line},"character":0}}"#);
        let range = format!(r#","range":{{"start":{},"end":{}}}"#, place(from), place(to));
        let found = of(&mut e, "textDocument/inlayHint", &range);
        let one = |h: &Json| {
            let edit = h.get("textEdits").map(|e| format!(" writes {:?}", text(e, "0/newText"))).unwrap_or_default();
            format!("{}:{} {}{edit}", get(h, "position/line"), get(h, "position/character"), text(h, "label"))
        };
        all(&found).iter().map(one).collect::<Vec<_>>()
    };
    let add = line("pub rule add");
    // `task` is a call of its type, `title:` stands there, and the rule writes its `@uses`.
    let types = [
        format!(r#"{}:11 : List[Int] writes ": List[Int]""#, add + 2),
        format!(r#"{}:10 : Int writes ": Int""#, add + 3),
    ];
    assert_eq!(hints(0, add + 7), types);
    let finish = line("rule finish");
    let of_finish = [
        format!(r#"{finish}:31 @uses(tasks.write) writes "@uses(tasks.write)\n""#),
        format!(r#"{}:10 : Task writes ": Task""#, finish + 1),
    ];
    assert_eq!(hints(finish, finish + 8), of_finish);
    let test = line("test finishes");
    let names = [
        format!("{}:6 no:", test + 1),
        format!("{}:9 title:", test + 1),
        format!("{}:9 no:", test + 2),
        format!("{}:12 who:", test + 2),
    ];
    assert_eq!(hints(test, test + 6), names);
}

/// What a hint writes is right where it stands: a type is called as this module calls it, and no `let` writes one that
/// has no name here, that is a function or that belongs to the language.
#[test]
fn a_hint_writes_what_can_stand_there() {
    let shop = "pub type Item(n: Int);\npub fn one() -> Item = Item(1);\n";
    let body = "fn all(f: Text -> Text, m: Map[Int, Text]) -> Int = {
  let i = one();
  let more = [i];
  let g = f;
  let r = 1..=3;
  let e = m.entries;
  return more.size + e.size + g(\"\").size + i.n;
}
";
    let hints = |uses: &str| {
        let program = format!("{uses}{body}");
        let mut e = Editor::open_on("hint-writes", &[("a.slg", &program), ("shop.slg", shop)]);
        e.open("a.slg");
        let all_of_it = r#""range":{"start":{"line":0,"character":0},"end":{"line":12,"character":0}}"#;
        let params = format!(r#"{{"textDocument":{{"uri":"{}"}},{all_of_it}}}"#, e.uri("a.slg"));
        let found = e.ask("textDocument/inlayHint", &params).unwrap();
        let writes = |h: &Json| h.get("textEdits").map(|e| text(e, "0/newText").to_string());
        all(&found).iter().map(|h| (text(h, "label").to_string(), writes(h))).collect::<Vec<_>>()
    };
    let as_shown = |label: &str, writes: Option<&str>| (label.to_string(), writes.map(str::to_string));
    let rest =
        [as_shown(": Text -> Text", None), as_shown(": Range[Int]", None), as_shown(": List[Entry[Int, Text]]", None)];
    let of = |item: Option<&str>, items: Option<&str>| {
        [&[as_shown(": Item", item), as_shown(": List[Item]", items)][..], &rest].concat()
    };
    assert_eq!(hints("use shop.one;\n"), of(None, None));
    assert_eq!(hints("use shop.one;\nuse shop;\n"), of(Some(": shop.Item"), Some(": List[shop.Item]")));
    assert_eq!(hints("use shop.one;\nuse shop.Item;\n"), of(Some(": Item"), Some(": List[Item]")));
}

#[test]
fn a_call_that_is_written_shows_what_it_takes() {
    let mut e = board("signature");
    let mut typed = |what: &str| {
        let text = BOARD.replace("  finish(1, \"ana\");\n", &format!("  {what}\n"));
        e.change(BOARD_AT, &text);
        let place = e.at(BOARD_AT, &format!("  {what}|\n"), "");
        let found = e.ask("textDocument/signatureHelp", &place).unwrap();
        let label = found.get("signatures").map(|_| text_of(&found));
        label.unwrap_or_default()
    };
    fn text_of(found: &Json) -> String {
        let one = get(found, "signatures/0");
        let next = usize::try_from(get(found, "activeParameter").as_int().unwrap()).unwrap();
        let params = all(get(one, "parameters"));
        format!("{} at {}", text(one, "label"), params.get(next).map_or("none", |x| text(x, "label")))
    }
    assert_eq!(typed("finish("), "finish(no: Int, who: Text) at no: Int");
    assert_eq!(typed("finish(1, "), "finish(no: Int, who: Text) at who: Text");
    assert_eq!(typed("finish(who: \"ana, bob"), "finish(no: Int, who: Text) at who: Text");
    let record = "Task(no: Int, title: Title, status: Status = Open)";
    assert_eq!(typed("assert Task(1, title: \"a\", "), format!("{record} at status: Status = Open"));
    assert_eq!(typed("assert is_open(Task("), format!("{record} at no: Int"));
    assert_eq!(typed("assert tasks[1].status == Done("), "Done(by: Text) at by: Text");
    let line = typed("out.line(");
    assert!(line.starts_with("out.line(text: Text)") && line.ends_with("at text: Text"), "{line}");
    // A member of a value, by the type of that.
    let filter = typed("assert tasks.keys.filter(");
    assert!(filter.starts_with("filter(") && filter.contains("Int -> Bool"), "{filter}");
    assert_eq!(typed("assert (1 + "), "");
}

#[test]
fn who_calls_a_rule_and_what_it_calls() {
    let mut e = board("calls");
    e.open(LAWS_AT);
    let place = e.at(BOARD_AT, "pub rule a|dd", "");
    let items = e.ask("textDocument/prepareCallHierarchy", &place).unwrap();
    let add = get(&items, "0").clone();
    assert_eq!((text(&add, "name"), text(&add, "detail")), ("add", "rule todo.board.add"));
    let nothing = e.at(BOARD_AT, "state ta|sks", "");
    assert_eq!(e.ask("textDocument/prepareCallHierarchy", &nothing).unwrap(), Json::Null);
    let mut ask = |way: &str, item: &Json| {
        let found = e.ask(&format!("callHierarchy/{way}Calls"), &format!(r#"{{"item":{item}}}"#)).unwrap();
        let end = if way == "incoming" { "from" } else { "to" };
        let one = |c: &Json| {
            let ranges: Vec<String> = all(get(c, "fromRanges")).iter().map(range).collect();
            (format!("{} {}", text(c, &format!("{end}/detail")), ranges.join(" ")), get(c, end).clone())
        };
        all(&found).iter().map(one).collect::<Vec<_>>()
    };
    let test = line("test finishes");
    let callers = ask("incoming", &add);
    let said: Vec<&str> = callers.iter().map(|(said, _)| said.as_str()).collect();
    let by_test = format!("test todo.board.finishes {0}:2-{0}:5", test + 1);
    assert_eq!(said, [by_test.as_str(), "law todo.laws.numbers_fit 2:31-2:34"]);
    let called = ask("outgoing", &callers[0].1);
    let said: Vec<&str> = called.iter().map(|(said, _)| said.split(' ').nth(1).unwrap()).collect();
    assert_eq!(said, ["todo.board.add", "todo.board.finish", "todo.board.is_open"]);
}

#[test]
fn a_declaration_is_found_by_some_of_its_letters() {
    let mut e = board("symbols");
    let mut found = |query: &str| {
        let found = e.ask("workspace/symbol", &format!(r#"{{"query":"{query}"}}"#)).unwrap();
        let one = |s: &Json| format!("{} {}", text(s, "containerName"), text(s, "name"));
        all(&found).iter().map(one).collect::<Vec<_>>()
    };
    assert_eq!(found("title"), ["todo.model Title"]);
    assert_eq!(found("NUMF"), ["todo.laws numbers_fit"]);
    assert_eq!(found("board.fin"), ["todo.board finish", "todo.board finishes"]);
    assert_eq!(found("zzz"), Vec::<String>::new());
    assert_eq!(found("").len(), 11);
}
