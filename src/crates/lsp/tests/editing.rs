//! What an editor sees of a program while somebody writes it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use spec_lang_testing::Config;
use spec_lang_verbs::Overlay;
use spec_lang_verbs::land::{Verdict, land};
use spec_lang_wire::Json;
use support::{Editor, get, json, range};

const MODEL: &str = "\
pub type Title = Text where self.size <= 200;
pub type Status = Open | Done(by: Text);
pub type Task(no: Int, title: Title, status: Status = Open);
";

const BOARD: &str = "\
use todo.model.Task;
use todo.model.Title;

state tasks: Map[Int, Task];

@why(\"a number is given once\")
@uses(tasks[no].write)
@guard(not (no in tasks) else Taken)
pub rule add(no: Int, title: Title) = {
  let task = Task(no, title: title);
  tasks[no] = task;
}

fn count(all: Map[Int, Task]) -> Int = all.size;

test adds_one = {
  add(1, title: \"milk\");
  assert count(tasks) == 1 and tasks[1].title == \"milk\";
}
";

const LAWS: &str = "\
use todo.board;

law numbers_fit(t: Trace[board.add]) = t.states.all(w => w.tasks.keys.all(n => w.tasks[n].no == n));
";

/// The modules are `todo.model` and so on, and no lock file says from where.
const FILES: [(&str, &str); 3] =
    [("src/todo/model.slg", MODEL), ("src/todo/board.slg", BOARD), ("src/todo/laws.slg", LAWS)];
const MODEL_AT: &str = "src/todo/model.slg";
const BOARD_AT: &str = "src/todo/board.slg";
const LAWS_AT: &str = "src/todo/laws.slg";

fn todo(name: &str) -> Editor {
    Editor::open_on(name, &FILES)
}

#[test]
fn what_is_wrong_is_shown_while_somebody_types() {
    let mut e = todo("types");
    e.open(BOARD_AT);
    e.change(BOARD_AT, &BOARD.replace("tasks[no] = task;", "tasks[no] = tsak;"));
    let shown = e.shows(BOARD_AT, &["E-NAME-UNKNOWN 10:14-10:18"]);
    assert!(get(&shown[0], "message").as_str().unwrap().contains("`tsak`"), "{}", shown[0]);
    assert_eq!((get(&shown[0], "severity"), get(&shown[0], "source")), (&1.into(), &"spec-lang".into()));
    e.change(BOARD_AT, &BOARD.replace("tasks[no] = task;", "tasks[no] = ;"));
    e.shows(BOARD_AT, &["E-PARSE 10:14-10:15"]);
    // In a file that is not open.
    e.change(BOARD_AT, &BOARD.replace("tasks", "all_tasks"));
    e.shows(BOARD_AT, &[]);
    e.change(BOARD_AT, BOARD);
    e.shows(BOARD_AT, &[]);
}

/// The columns are UTF-16 units: `😀` is two of them and four bytes.
#[test]
fn a_place_behind_a_rare_character_is_the_editors() {
    let mut e = Editor::open_on("units", &[("m.slg", "")]);
    e.open("m.slg");
    e.change("m.slg", "fn f() -> Text = \"😀ü\".trim().take(nobody);\n");
    e.shows("m.slg", &["E-NAME-UNKNOWN 0:35-0:41"]);
}

/// The checks are run when a document is opened and when it is saved, not at each key.
#[test]
fn a_red_check_is_shown_where_it_failed() {
    let mut e = todo("checks");
    e.open(BOARD_AT);
    let red = BOARD.replace("count(tasks) == 1", "count(tasks) == 2");
    e.change(BOARD_AT, &red);
    e.save(BOARD_AT);
    let shown = e.shows(BOARD_AT, &["F-TEST 17:9-17:55"]);
    assert_eq!(get(&shown[0], "severity"), &Json::from(1));
    e.change(BOARD_AT, BOARD);
    e.save(BOARD_AT);
    e.shows(BOARD_AT, &[]);
    // A law, with the calls that break it.
    let mut e = todo("law");
    e.open(LAWS_AT);
    e.open(BOARD_AT);
    e.change(BOARD_AT, &BOARD.replace("Task(no,", "Task(no + 1,"));
    e.save(BOARD_AT);
    let shown = e.shows(LAWS_AT, &["F-LAW 2:39-2:99"]);
    assert!(get(&shown[0], "message").as_str().unwrap().contains("numbers_fit_counterexample"));
}

#[test]
fn an_error_brings_the_edit_that_mends_it() {
    let mut e = todo("mends");
    e.open(BOARD_AT);
    e.change(BOARD_AT, &BOARD.replace("tasks[no] = task;", "tasks[no] = tsak;"));
    e.shows(BOARD_AT, &["E-NAME-UNKNOWN 10:14-10:18"]);
    let place = |line: u32| format!(r#"{{"line":{line},"character":15}}"#);
    let mut ask = |line: u32| {
        let context = r#""context":{"diagnostics":[]}"#;
        let range = format!(r#""range":{{"start":{0},"end":{0}}}"#, place(line));
        let params = format!(r#"{{"textDocument":{{"uri":"{}"}},{range},{context}}}"#, e.uri(BOARD_AT));
        e.ask("textDocument/codeAction", &params).unwrap()
    };
    assert_eq!(ask(3), json("[]"));
    let actions = ask(10);
    assert_eq!(get(&actions, "0/title"), &Json::from("Write `task`"));
    assert_eq!(get(&actions, "0/kind"), &Json::from("quickfix"));
    assert_eq!(e.applied(get(&actions, "0/edit"))[BOARD_AT], BOARD);
}

#[test]
fn a_word_leads_to_its_declaration_and_its_uses() {
    let mut e = todo("leads");
    e.open(BOARD_AT);
    e.open(LAWS_AT);
    let mut place = |path: &str, mark: &str| {
        let params = e.at(path, mark, "");
        let found = e.ask("textDocument/definition", &params).unwrap();
        let uri = get(&found, "uri").as_str().unwrap().rsplit_once("todo/").unwrap().1.to_string();
        format!("{uri} {}", range(get(&found, "range")))
    };
    let cases = [
        // A type of another file, a state, a local, a parameter in its body and at a call, a field.
        (BOARD_AT, "= Ta|sk(no", "model.slg 2:9-2:13"),
        (BOARD_AT, "|tasks[no] = task", "board.slg 3:6-3:11"),
        (BOARD_AT, "= tas|k;", "board.slg 9:6-9:10"),
        (BOARD_AT, "title: titl|e)", "board.slg 8:22-8:27"),
        (BOARD_AT, "add(1, ti|tle:", "board.slg 8:22-8:27"),
        (BOARD_AT, "tasks[1].tit|le", "model.slg 2:23-2:28"),
        (LAWS_AT, "use todo.bo|ard;", "board.slg 0:0-0:0"),
        // A state read from a world of a trace.
        (LAWS_AT, "w.ta|sks.keys", "board.slg 3:6-3:11"),
        (LAWS_AT, "w.tasks[n].n|o", "model.slg 2:14-2:16"),
    ];
    for (path, mark, want) in cases {
        assert_eq!(place(path, mark), want, "{mark}");
    }
    let mut uses = |mark: &str, with: bool| {
        let params = e.at(BOARD_AT, mark, &format!(r#","context":{{"includeDeclaration":{with}}}"#));
        let found = e.ask("textDocument/references", &params).unwrap();
        found.as_arr().unwrap().iter().map(|l| range(get(l, "range"))).collect::<Vec<_>>()
    };
    let states = uses("state ta|sks", true);
    assert_eq!(states.len(), 8, "{states:?}");
    assert_eq!(uses("state ta|sks", false).len(), 7);
    let nothing = e.at(BOARD_AT, "= {\n  l|et", "");
    assert_eq!(e.ask("textDocument/definition", &nothing).unwrap(), Json::Null);
}

/// The two texts are laid beside each other once for all the uses of a name, or this takes longer than an editor waits.
#[test]
fn a_name_may_have_ten_thousand_uses() {
    const USES: usize = 10_000;
    let mut e = todo("many-uses");
    let text =
        format!("fn all(x: Int) -> List[Int] = [{}x];\nfn said() -> (Text, Int) = (\"😀\", 1);\n", "x, ".repeat(USES));
    std::fs::write(e.dir.join("src/many.slg"), &text).unwrap();
    e.open("src/many.slg");
    e.change("src/many.slg", &format!("\n{text}"));
    let params = e.at("src/many.slg", "all(|x: Int)", r#","context":{"includeDeclaration":false}"#);
    let found = e.ask("textDocument/references", &params).unwrap();
    let ranges: Vec<String> = found.as_arr().unwrap().iter().map(|l| range(get(l, "range"))).collect();
    let begins = "fn all(x: Int) -> List[Int] = [".len();
    let last = begins + 3 * USES;
    assert_eq!((ranges.len(), &ranges[0]), (USES + 1, &format!("1:{begins}-1:{}", begins + 1)));
    assert_eq!(ranges[USES], format!("1:{last}-1:{}", last + 1));
}

/// The program does not load at this moment; what is not being changed still has its answers, where it stands now.
#[test]
fn a_word_leads_somewhere_while_another_line_is_written() {
    let mut e = todo("broken");
    e.open(BOARD_AT);
    e.shows(BOARD_AT, &[]);
    let broken = BOARD.replace("  tasks[no] = task;\n", "  tasks[no] = \n\n  task;\n  let x = (;\n");
    e.change(BOARD_AT, &broken);
    let params = e.at(BOARD_AT, "cou|nt(tasks)", "");
    let found = e.ask("textDocument/definition", &params).unwrap();
    let line = broken.lines().position(|l| l.starts_with("fn count")).unwrap();
    assert_eq!(range(get(&found, "range")), format!("{line}:3-{line}:8"));
    let hover = e.ask("textDocument/hover", &params).unwrap();
    assert!(get(&hover, "contents/value").as_str().unwrap().contains("fn count(all: Map[Int, Task]) -> Int"));
}

#[test]
fn a_hover_shows_a_declaration_and_what_leans_on_it() {
    let mut e = todo("hover");
    e.open(BOARD_AT);
    let mut hover = |mark: &str| {
        let params = e.at(BOARD_AT, mark, "");
        let found = e.ask("textDocument/hover", &params).unwrap();
        get(&found, "contents/value").as_str().unwrap().to_string()
    };
    let rule = hover("pub rule a|dd");
    assert!(rule.starts_with("```slg\n@why(\"a number is given once\")\n@uses(tasks[no].write)\n"), "{rule}");
    assert!(rule.ends_with("`todo.board.add`: 2 checks reach it, 2 declarations name it."), "{rule}");
    let local = "```slg\ntask: Task\n```\n\n```slg\nlet task = Task(no, title: title);\n```";
    assert_eq!((hover("= tas|k;").as_str(), hover("let ta|sk =").as_str()), (local, local));
    assert_eq!(hover("= all.si|ze;"), "```slg\nall.size: Int\n```");
    let field = hover("tasks[1].tit|le");
    assert!(field.contains("pub type Task(") && field.ends_with("Of `todo.model.Task`."), "{field}");
}

/// The editor's edit is the one of `spec-lang edit --rename`: every file, the law's `w.tasks`, the lock file.
#[test]
fn a_new_name_reaches_every_file() {
    let mut e = todo("rename");
    std::fs::write(e.dir.join("src/spec-lang.lock"), "{\n  \"format\": 1\n}\n").unwrap();
    e.open(BOARD_AT);
    let place = e.at(BOARD_AT, "state ta|sks", "");
    assert_eq!(range(&e.ask("textDocument/prepareRename", &place).unwrap()), "3:6-3:11");
    let to = |e: &Editor, mark: &str, name: &str| e.at(BOARD_AT, mark, &format!(r#","newName":"{name}""#));
    let params = to(&e, "state ta|sks", "items");
    let edit = e.ask("textDocument/rename", &params).unwrap();
    let files = e.applied(&edit);
    assert_eq!(files[LAWS_AT], LAWS.replace("w.tasks", "w.items"));
    assert_eq!(files[BOARD_AT], BOARD.replace("tasks", "items"));
    assert!(files["src/spec-lang.lock"].contains(r#""todo.board.items": "todo.board.tasks""#), "{files:?}");
    assert_eq!(files.len(), 3);
    // A parameter, at a call too, and nothing else that is called so.
    let params = to(&e, "add(no: Int, tit|le", "name");
    let edit = e.ask("textDocument/rename", &params).unwrap();
    let files = e.applied(&edit);
    let want = BOARD.replace("title: Title)", "name: Title)").replace("title: title)", "title: name)");
    assert_eq!(files[BOARD_AT], want.replace("add(1, title:", "add(1, name:"));
    // What cannot be.
    for (mark, name, why) in [
        ("state ta|sks", "count", "`count` is declared twice"),
        ("state ta|sks", "9", "`9` is no name"),
        ("Map[I|nt, Task];", "Whole", "no name of the program stands here"),
    ] {
        let params = to(&e, mark, name);
        let refused = e.ask("textDocument/rename", &params).unwrap_err();
        assert!(get(&refused, "message").as_str().unwrap().contains(why), "{refused}");
    }
}

/// The lock file names what is written: a use of a kind and not what it stands for, a member and not its type.
#[test]
fn what_a_new_name_leaves_in_the_lock_file() {
    let kind = "@allows(module)\nkind lamp(data: List[Field]) {\n  pub state used: Int = 0;\n\n  pub state this: Bool = false;\n}\n";
    let home = "use lamps;\n\nlamp Hall;\n\ntype Seat(no: Int) {\n  fn free(s: Seat) -> Bool = s.no > 0;\n}\n";
    let files = [("lamps.slg", kind), ("home.slg", home), ("spec-lang.lock", "{\n  \"format\": 1\n}\n")];
    let mut e = Editor::open_on("first-names", &files);
    e.open("home.slg");
    for (mark, name, moves) in [
        ("lamp Ha|ll;", "Porch", r#"{"home.Porch":"home.Hall"}"#),
        ("fn fr|ee(", "open", r#"{"home.Seat.open":"home.Seat.free"}"#),
        ("type Se|at(", "Chair", r#"{"home.Chair":"home.Seat","home.Chair.free":"home.Seat.free"}"#),
    ] {
        let place = e.at("home.slg", mark, &format!(r#","newName":"{name}""#));
        let edit = e.ask("textDocument/rename", &place).unwrap();
        let lock = e.applied(&edit)["spec-lang.lock"].split_whitespace().collect::<String>();
        assert_eq!(lock, format!(r#"{{"format":1,"moves":{moves}}}"#));
    }
}

/// `land` knows a declaration by the lock file: that a guard went out is said, though the rule has a new name and nothing
/// here calls it.
#[test]
fn a_guard_that_goes_out_with_the_old_name_is_missed() {
    let text = "state seats: Map[Int, Text];\n\ntype Board() {\n  @guard(not (no in seats) else Taken)\n  rule put(no: Int, who: Text) = {\n    seats[no] = who;\n  }\n}\n\ntest nobody_sits = {\n  assert seats.size == 0;\n}\n";
    let files = [("hall.slg", text), ("spec-lang.lock", "{\n  \"format\": 1\n}\n")];
    let mut e = Editor::open_on("guard-gone", &files);
    let git = |args: &[&str]| {
        let mut command = std::process::Command::new("git");
        // Under a git hook these name the repository of the hook.
        for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
            command.env_remove(of_a_hook);
        }
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        assert!(command.args(who).args(args).current_dir(&e.dir).status().unwrap().success(), "{args:?}");
    };
    git(&["init", "-q", "."]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "one"]);
    e.open("hall.slg");
    let edit = e.ask("textDocument/rename", &e.at("hall.slg", "rule pu|t(", r#","newName":"place""#)).unwrap();
    for (path, text) in e.applied(&edit) {
        std::fs::write(e.dir.join(path), text.replace("  @guard(not (no in seats) else Taken)\n", "")).unwrap();
    }
    let landing = land(&e.dir, "HEAD", &Overlay::new(), Config::default()).unwrap();
    let weaker: Vec<_> = landing.weaker.iter().map(|w| (w.is.decl.as_str(), w.what.join("\n"))).collect();
    assert_eq!(weaker, [("hall.Board.place", "`@guard(not (no in seats) else Taken)` is gone".to_string())]);
    assert_eq!(landing.verdict(), Verdict::Weaker);
}

/// A parameter of a member is what one of a declaration that stands alone is, wherever somebody points at it.
#[test]
fn a_parameter_of_a_member_is_found_at_every_call() {
    let text = "state seats: Map[Int, Text];\n\ntype Board() {\n  rule put(no: Int, who: Text) = {\n    seats[no] = who;\n  }\n}\n\ntest sits = {\n  Board.put(no: 1, who: \"ana\");\n}\n";
    let mut e = Editor::open_on("member", &[("hall.slg", text)]);
    e.open("hall.slg");
    for mark in ["(no: Int, w|ho", "seats[no] = w|ho", "(no: 1, w|ho"] {
        let hover = e.ask("textDocument/hover", &e.at("hall.slg", mark, "")).unwrap();
        let said = get(&hover, "contents/value").as_str().unwrap();
        assert!(said.ends_with("Of `hall.Board.put`."), "{mark}: {said}");
        let place = e.at("hall.slg", mark, r#","context":{"includeDeclaration":true}"#);
        let found = e.ask("textDocument/references", &place).unwrap();
        assert_eq!(found.as_arr().map(<[_]>::len), Some(3), "{mark}: {found}");
        let edit = e.ask("textDocument/rename", &e.at("hall.slg", mark, r#","newName":"name""#)).unwrap();
        assert_eq!(e.applied(&edit)["hall.slg"], text.replace("who", "name"), "{mark}");
    }
}

#[test]
fn a_text_has_an_outline_and_one_layout() {
    let mut e = todo("layout");
    e.open(BOARD_AT);
    let doc =
        format!(r#"{{"textDocument":{{"uri":"{}"}},"options":{{"tabSize":8,"insertSpaces":false}}}}"#, e.uri(BOARD_AT));
    assert_eq!(e.ask("textDocument/formatting", &doc).unwrap(), json("[]"));
    let messy = BOARD.replace("  let task", "      let   task").replace("tasks[no] = task;", "tasks[no]=task ;");
    e.change(BOARD_AT, &messy);
    let edits = e.ask("textDocument/formatting", &doc).unwrap();
    let uri = e.uri(BOARD_AT);
    let edit = json(&format!(r#"{{"changes":{{"{uri}":{edits}}}}}"#));
    assert_eq!(e.applied(&edit)[BOARD_AT], BOARD);
    // The rest of a text that does not parse is there, and its layout is left alone.
    e.change(BOARD_AT, &BOARD.replace("= all.size;", "= ;"));
    assert_eq!(e.ask("textDocument/formatting", &doc).unwrap(), json("[]"));
    let symbols = e.ask("textDocument/documentSymbol", &doc).unwrap();
    let names: Vec<_> = symbols.as_arr().unwrap().iter().map(|s| get(s, "name").as_str().unwrap()).collect();
    assert_eq!(names, ["tasks", "add", "adds_one"]);
    assert_eq!(range(get(&symbols, "1/selectionRange")), "8:9-8:12");
}

#[test]
fn a_name_is_offered_where_it_means_something() {
    let mut e = todo("offers");
    e.open(BOARD_AT);
    e.open(LAWS_AT);
    let mut offered = |path: &str, text: &str, mark: &str| {
        e.change(path, text);
        let params = e.at(path, mark, "");
        let found = e.ask("textDocument/completion", &params).unwrap();
        found.as_arr().unwrap().iter().map(|i| get(i, "label").as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let has = |all: &[String], want: &[&str], not: &[&str]| {
        assert!(want.iter().all(|w| all.iter().any(|a| a == w)), "{want:?} in {all:?}");
        assert!(!not.iter().any(|w| all.iter().any(|a| a == w)), "{not:?} not in {all:?}");
    };
    let typing = |what: &str| BOARD.replace("  tasks[no] = task;\n", &format!("  {what}\n"));
    has(
        &offered(BOARD_AT, &typing("ta"), "  ta|\n"),
        &["tasks", "task", "no", "title", "add", "Task", "let"],
        &["n", "all"],
    );
    // Behind a dot the members of the type, whatever the line still lacks.
    assert_eq!(offered(BOARD_AT, &typing("task."), "  task.|\n"), ["no", "status", "title"]);
    has(&offered(BOARD_AT, &typing("let n = tasks."), "tasks.|\n"), &["keys", "size"], &["title", "trim", "let"]);
    has(&offered(BOARD_AT, &typing("count(task.ti"), "task.ti|\n"), &["title"], &["size", "keys"]);
    has(&offered(BOARD_AT, &typing("task.title."), "title.|\n"), &["trim", "size"], &["title", "keys"]);
    // Without a mistake in the other file. A state of a trace has its time beside the states of the program.
    offered(BOARD_AT, BOARD, "state |tasks");
    assert_eq!(
        offered(LAWS_AT, &LAWS.replace("w.tasks.keys.all(n => w.tasks[n].no == n)", "w."), "w => w.|"),
        ["at", "tasks"]
    );
    has(&offered(BOARD_AT, &BOARD.replace("@uses(", "@u("), "@u|("), &["why", "uses", "guard"], &["tasks"]);
    has(
        &offered(BOARD_AT, &BOARD.replace("model.Title;", "model.T"), "model.T|\n"),
        &["Title", "Task", "Status"],
        &["let"],
    );
    has(
        &offered(LAWS_AT, &LAWS.replace("board.add]", "board.]"), "Trace[board.|]"),
        &["add", "tasks"],
        &["count", "size"],
    );
}

/// Where a declaration begins, its kind is asked for: one of the language or of a library that the module uses.
#[test]
fn a_kind_is_offered_where_a_declaration_begins() {
    let mut e = todo("kinds");
    e.open(BOARD_AT);
    let with_a_library = format!("use errors;\n{BOARD}");
    let mut offered = |text: &str, mark: &str| {
        e.change(BOARD_AT, text);
        let params = e.at(BOARD_AT, mark, "");
        let found = e.ask("textDocument/completion", &params).unwrap();
        found.as_arr().unwrap().iter().map(|i| get(i, "label").as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    // The words of a library are known from the last text that was a program.
    offered(&with_a_library, "state |tasks");
    for (typed, mark) in [("ta\n", "ta|\n"), ("pub ta\n", "pub ta|\n")] {
        let all = offered(&format!("{with_a_library}\n{typed}"), &format!("\n{mark}"));
        for kind in ["type", "state", "rule", "task", "flow", "law", "kind", "error"] {
            assert!(all.iter().any(|a| a == kind), "{kind} in {all:?}");
        }
        assert!(!all.iter().any(|a| ["let", "tasks", "Int"].contains(&a.as_str())), "{all:?}");
    }
}

/// A file that another program writes counts as soon as the editor says so.
#[test]
fn a_file_on_disk_counts_when_no_editor_has_it() {
    let mut e = todo("disk");
    e.open(BOARD_AT);
    e.shows(BOARD_AT, &[]);
    assert_eq!(get(&e.asked[0], "method"), &Json::from("client/registerCapability"));
    std::fs::write(e.dir.join(MODEL_AT), MODEL.replace("title: Title", "name: Title")).unwrap();
    e.tell("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
    e.shows(BOARD_AT, &["E-TYPE-ARITY 9:22-9:27", "E-TYPE-MISMATCH 17:40-17:45"]);
}

#[test]
fn the_server_begins_and_ends_as_the_protocol_says() {
    let mut e = Editor::new("life", &[("m.slg", "")]);
    let early = e.ask("textDocument/hover", "{}").unwrap_err();
    assert_eq!(get(&early, "code"), &Json::from(-32002));
    let hello = e.ask("initialize", r#"{"processId":null,"rootUri":null,"capabilities":{}}"#).unwrap();
    assert_eq!(get(&hello, "capabilities/positionEncoding"), &Json::from("utf-16"));
    e.tell("initialized", "{}");
    e.tell("$/setTrace", r#"{"value":"off"}"#);
    assert_eq!(get(&e.ask("textDocument/moniker", "{}").unwrap_err(), "code"), &Json::from(-32601));
    // A document nobody opened.
    let doc = r#"{"textDocument":{"uri":"file:///nowhere.slg"},"position":{"line":0,"character":0}}"#;
    assert_eq!(e.ask("textDocument/hover", doc).unwrap(), Json::Null);
    assert!(e.asked.is_empty(), "this editor watches no files for a server");
    assert_eq!(e.ask("shutdown", "null").unwrap(), Json::Null);
    assert_eq!(get(&e.ask("textDocument/hover", doc).unwrap_err(), "code"), &Json::from(-32600));
    e.tell("exit", "null");
    assert!(e.end());
    assert!(!Editor::new("gone", &[("m.slg", "")]).end(), "it was not told to shut down");
}

#[test]
fn a_library_above_the_project_is_found() {
    let library = ("libs/greet/contract.slg", "pub fn hello(who: Text) -> Text = \"hello {who}\";\n");
    let app = "use greet;\nfn say() -> Text = greet.hello(1);\n";
    let mut e = Editor::open_on("above", &[library, ("app/app.slg", app)]);
    e.open("app/app.slg");
    // It is known what `hello` takes.
    e.shows("app/app.slg", &["E-TYPE-MISMATCH 1:31-1:32"]);
}
