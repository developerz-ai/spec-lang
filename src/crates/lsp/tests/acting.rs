//! What an editor does with a program for whoever asks: mends it, pins it, and shows how it breaks.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use spec_lang_wire::{Json, Object};
use support::{Editor, get, json, range};

const AT: &str = "cards.slg";

const CARDS: &str = "\
type Person = Ana | Bob;
pub type Cup = Small | Large | Tea;

state cards: Map[Person, Int];

@why(\"every cup is a stamp\")
rule buy(who: Person) = {
  cards[who] = (cards[who] else 0) + 1;
}

@guard(from in cards and to in cards else NoCard)
rule join(from: Person, to: Person) = {
  cards[to] = cards[to] + cards[from];
  cards.remove(from);
}

@cases(1 -> 3)
pub fn price(cups: Int) -> Int = if cups > 10 then cups * 2 else cups * 3;

law no_stamp_is_lost(t: Trace[join]) =
  t.steps.all(s => s.after.cards.values.sum() == s.before.cards.values.sum());

test bought = {
  buy(Ana);
  cards -> Map(Ana -> 1);
}
";

/// The law and the row that hold nothing: `from` and `to` may be one card.
const RED: &str = "F-LAW 20:2-20:77";

/// An editor with a place for checks, stories and coverage, on a file it has open.
fn whole(name: &str, text: &str) -> Editor {
    let mut e = Editor::new(name, &[(AT, text)]);
    let can = r#"{"experimental":{"specLang":{"checks":true,"story":true}},"workspace":{"inlayHint":{"refreshSupport":true}}}"#;
    let hello = format!(r#"{{"processId":null,"rootUri":"{}","capabilities":{can}}}"#, e.uri(""));
    e.ask("initialize", &hello).unwrap();
    e.tell("initialized", "{}");
    e.open(AT);
    e
}

fn text<'a>(json: &'a Json, path: &str) -> &'a str {
    get(json, path).as_str().unwrap()
}

/// The actions at the place of a mark, of these kinds or of all.
fn actions(e: &mut Editor, mark: &str, only: Option<&str>) -> Vec<Json> {
    let at = json(&e.at(AT, mark, ""));
    let place = get(&at, "position").clone();
    let only: Option<Json> = only.map(|kind| [kind].into_iter().collect());
    let context = Object::new().set("diagnostics", Json::Arr(Vec::new())).set_opt("only", only);
    let params = Object::new()
        .set("textDocument", get(&at, "textDocument").clone())
        .set("range", Object::new().set("start", place.clone()).set("end", place))
        .set("context", context);
    let found = e.ask("textDocument/codeAction", &Json::from(params).to_string()).unwrap();
    found.as_arr().unwrap().to_vec()
}

fn titles(all: &[Json]) -> Vec<&str> {
    all.iter().map(|a| text(a, "title")).collect()
}

fn titled<'a>(all: &'a [Json], title: &str) -> &'a Json {
    all.iter().find(|a| text(a, "title") == title).unwrap_or_else(|| panic!("no {title:?} in {:?}", titles(all)))
}

/// Do what the command of an action says.
fn carry_out(e: &mut Editor, action: &Json) -> Json {
    let command = get(action, "command");
    let params = Object::new()
        .set("command", get(command, "command").clone())
        .set("arguments", get(command, "arguments").clone());
    e.ask("workspace/executeCommand", &Json::from(params).to_string()).unwrap()
}

/// Wait for a message of the server that is one of these.
fn wait(e: &mut Editor, is_it: impl Fn(&Json) -> bool) -> Json {
    loop {
        let said = e.hear();
        if is_it(&said) {
            return said;
        }
    }
}

fn is_method(said: &Json, method: &str) -> bool {
    said.get("method").and_then(Json::as_str) == Some(method)
}

#[test]
fn one_mistake_is_mended_or_all_of_its_kind() {
    // A declaration tells of its first mistake, so the second is in another.
    let twice = format!("{}\ntest again = {{ byu(Bob); }}\n", CARDS.replace("buy(Ana);", "byu(Ana);"));
    let mut e = whole("alike", &twice);
    e.shows(AT, &["E-NAME-UNKNOWN 23:2-23:5", "E-NAME-UNKNOWN 27:15-27:18"]);
    let all = actions(&mut e, "  b|yu(Ana)", None);
    assert_eq!(titles(&all), ["Write `buy`", "Mend all 2 of E-NAME-UNKNOWN in this file"]);
    assert_eq!(e.applied(get(&all[0], "edit"))[AT], twice.replace("byu(Ana)", "buy(Ana)"));
    let mended = twice.replace("byu", "buy");
    assert_eq!(e.applied(get(&all[1], "edit"))[AT], mended);
    // Whoever mends when a file is saved asks for that kind, wherever the cursor is; nobody else is offered it.
    let on_save = actions(&mut e, "type Per|son", Some("source.fixAll"));
    assert_eq!(e.applied(get(&on_save[0], "edit"))[AT], mended);
    assert_eq!(get(&on_save[0], "kind"), &Json::from("source.fixAll"));
    assert!(actions(&mut e, "type Per|son", None).is_empty());
    assert!(actions(&mut e, "  b|yu(Ana)", Some("refactor")).is_empty());
    // Each code leads to its page.
    let shown = e.shows(AT, &["E-NAME-UNKNOWN 23:2-23:5", "E-NAME-UNKNOWN 27:15-27:18"]);
    assert!(text(&shown[0], "codeDescription/href").ends_with("/errors/E-NAME-UNKNOWN"));
}

#[test]
fn the_arms_that_are_missing_are_written() {
    let of_a_cup = "\nfn size(c: Cup) -> Int = match c {\n  Small => 1;\n};\n".replace("};", "}");
    let mut e = whole("arms", &format!("{CARDS}{of_a_cup}"));
    e.shows(AT, &["E-MATCH-MISSING 27:31-27:32"]);
    let all = actions(&mut e, "match |c", None);
    let text = e.applied(get(titled(&all, "Write the arms that are missing"), "edit"))[AT].clone();
    let arms = text.split("Small => 1;").nth(1).unwrap();
    assert!(arms.contains("Large =>") && arms.contains("Tea =>"), "{arms}");
}

/// The rows are looked for beside the server, and come as an edit that the server asks the editor to make.
#[test]
fn the_edges_of_a_choice_are_pinned() {
    let mut e = whole("edges", CARDS);
    e.shows(AT, &[RED]);
    let all = actions(&mut e, "fn pri|ce", Some("refactor"));
    assert_eq!(titles(&all), ["Write the `@cases` at its edges"], "no other module to go to");
    assert_eq!(carry_out(&mut e, &all[0]), Json::Null);
    let asked = wait(&mut e, |said| is_method(said, "workspace/applyEdit"));
    let pinned = e.applied(get(&asked, "params/edit"))[AT].clone();
    // They go into the table that is there.
    assert!(pinned.contains("10 -> 30") && pinned.contains("11 -> 22"), "{pinned}");
    assert_eq!(pinned.matches("@cases").count(), 1, "{pinned}");
    // They are green, and so is every check that was.
    e.change(AT, &pinned);
    e.save(AT);
    let line = pinned.lines().position(|l| l.starts_with("  t.steps.all")).unwrap();
    e.shows(AT, &[&format!("F-LAW {line}:2-{line}:77")]);
    // A rule gets a test.
    let all = actions(&mut e, "rule jo|in", Some("refactor.rewrite"));
    assert_eq!(titles(&all), ["Write a test of its edges"]);
    carry_out(&mut e, &all[0]);
    let asked = wait(&mut e, |said| is_method(said, "workspace/applyEdit"));
    let pinned = e.applied(get(&asked, "params/edit"))[AT].clone();
    assert!(pinned.contains("test join_at_its_edges"), "{pinned}");
    // What chooses nothing has no edges, and the editor says so.
    let all = actions(&mut e, "rule bu|y", Some("refactor"));
    carry_out(&mut e, &all[0]);
    let said = wait(&mut e, |said| is_method(said, "window/showMessage"));
    assert!(text(&said, "params/message").contains("no rows for `cards.buy`"), "{said}");
}

/// At a hole there is a command that looks, and then what it found: nothing is written before somebody picks one.
#[test]
fn a_hole_is_offered_the_bodies_that_pass() {
    let hole = "@cases((2) -> 5, (3) -> 7, (0) -> 1, (-4) -> -7)\nfn odd(n: Int) -> Int = ?odd;\n";
    let mut e = whole("hole", hole);
    let all = actions(&mut e, "= ?o|dd", None);
    let look = titled(&all, "Look for bodies for `odd`");
    assert_eq!(carry_out(&mut e, look), Json::Null);
    let said = wait(&mut e, |said| is_method(said, "window/showMessage"));
    assert!(text(&said, "params/message").contains("for ?odd"), "{said}");
    let all = actions(&mut e, "= ?o|dd", None);
    let first = all.iter().find(|a| text(a, "title").starts_with("Write `n + n + 1`: 4 checks pass")).unwrap();
    assert_eq!(e.applied(get(first, "edit"))[AT], hole.replace("?odd", "n + n + 1"));
    // Another text is another program: what was found is of the one before.
    e.change(AT, &hole.replace("-7", "-6"));
    titled(&actions(&mut e, "= ?o|dd", None), "Look for bodies for `odd`");
}

/// A declaration goes to another module, and every word that names it follows.
#[test]
fn a_declaration_moves_to_another_module() {
    let files = [
        ("a.slg", "pub type No = Int;\npub fn next(n: No) -> No = n + 1;\n"),
        ("b.slg", "use a;\n\nfn two(n: a.No) -> a.No = a.next(a.next(n));\n"),
    ];
    let mut e = Editor::open_on("move", &files);
    e.open("a.slg");
    e.shows("a.slg", &[]);
    let place = e.at("a.slg", "fn ne|xt", "");
    let position = get(&json(&place), "position").clone();
    let range = Object::new().set("start", position.clone()).set("end", position);
    let doc = Object::new().set("uri", e.uri("a.slg"));
    let context = json(r#"{"diagnostics":[],"only":["refactor.move"]}"#);
    let params = Object::new().set("textDocument", doc).set("range", range).set("context", context);
    let all = e.ask("textDocument/codeAction", &Json::from(params).to_string()).unwrap();
    let all = all.as_arr().unwrap();
    assert_eq!(titles(all), ["Move `next` to `b`"]);
    carry_out(&mut e, &all[0]);
    let asked = wait(&mut e, |said| is_method(said, "workspace/applyEdit"));
    let files = e.applied(get(&asked, "params/edit"));
    assert_eq!(files["a.slg"], "pub type No = Int;\n");
    let there = "use a;\nuse a.No;\n\nfn two(n: a.No) -> a.No = next(next(n));\npub fn next(n: No) -> No = n + 1;\n";
    assert_eq!(files["b.slg"], there);
}

/// From the line of a broken law: the run that breaks it, step by step.
#[test]
fn a_broken_law_is_told_as_a_story() {
    let mut e = whole("story", CARDS);
    e.shows(AT, &[RED]);
    let mut story = Json::Null;
    while story == Json::Null {
        let all = actions(&mut e, "  t.st|eps.all", None);
        let shows = all.iter().find(|a| text(a, "title") == "Show the run that breaks this");
        if let Some(shows) = shows {
            assert_eq!(text(shows, "command/command"), "spec-lang.showStory", "the editor's own command");
            let arguments = get(shows, "command/arguments").to_string();
            let ask = format!(r#"{{"command":"spec-lang.story","arguments":{arguments}}}"#);
            story = e.ask("workspace/executeCommand", &ask).unwrap();
        }
    }
    let told = text(&story, "markdown").to_string();
    for part in ["No stamp is lost", "- **When** somebody joins ana, to ana", "card ana is gone", "It does not hold"] {
        assert!(told.contains(part), "{part:?} in {told}");
    }
    let at_its_name = actions(&mut e, "law no_st|amp", Some("quickfix"));
    titled(&at_its_name, "Show the run that breaks this");
    // The same where somebody points at the law, by its name or by the word before it.
    for mark in ["law no_st|amp", "la|w no_stamp"] {
        let place = e.at(AT, mark, "");
        let hover = e.ask("textDocument/hover", &place).unwrap();
        assert!(text(&hover, "contents/value").contains(told.trim_end()), "{mark}: {hover}");
    }
    // Nobody knows how the next text does.
    e.change(AT, &CARDS.replace("cards.remove(from);", ""));
    let ask = format!(r#"{{"command":"spec-lang.story","arguments":["{}","cards.no_stamp_is_lost"]}}"#, e.uri(AT));
    assert_eq!(e.ask("workspace/executeCommand", &ask).unwrap(), Json::Null);
}

/// An edit that was run and makes the red check green is offered as soon as it is found.
#[test]
fn a_red_check_gets_the_edit_that_was_run() {
    let wrong =
        CARDS.replace("else 0) + 1;", "else 0) + 2;").replace("from in cards and", "from != to and from in cards and");
    let mut e = whole("mended", &wrong);
    e.shows(AT, &["F-TEST 24:2-24:25"]);
    let mut fixes = Vec::new();
    while fixes.is_empty() {
        let all = actions(&mut e, "  cards -> M|ap(Ana", None);
        fixes = all.into_iter().filter(|a| a.get("isPreferred") == Some(&Json::from(true))).collect();
    }
    let text = e.applied(get(&fixes[0], "edit"))[AT].clone();
    e.change(AT, &text);
    e.save(AT);
    e.shows(AT, &[]);
}

/// The place for checks: every one with its rows, and how each ended.
#[test]
fn an_editor_with_a_place_for_checks_hears_of_each() {
    let mut e = whole("panel", CARDS);
    let done = |said: &Json| is_method(said, "spec-lang/checks") && get(said, "params/running") == &Json::from(false);
    let said = wait(&mut e, done);
    let all = get(&said, "params/checks").as_arr().unwrap();
    let one = |c: &Json| {
        let rows = get(c, "rows").as_arr().unwrap().len();
        let ended: Vec<&str> = get(c, "ended").as_arr().unwrap().iter().map(|e| text(e, "status")).collect();
        format!("{} {} {} {rows} {}", text(c, "kind"), text(c, "decl"), range(get(c, "range")), ended.join(","))
    };
    let want = [
        "case cards.price 17:7-17:12 1 pass",
        "law cards.no_stamp_is_lost 19:4-19:20 0 fail",
        "test cards.bought 22:5-22:11 0 pass",
    ];
    assert_eq!(all.iter().map(one).collect::<Vec<_>>(), want);
    assert_eq!((text(&all[0], "rows/0/label"), get(&all[0], "ended/0/row")), ("1 -> 3", &Json::from(0)));
    assert_eq!(range(get(&all[1], "ended/0/at/range")), "20:2-20:77");
    // One is asked for: the others stay as they are.
    let ask = format!(r#"{{"command":"spec-lang.run","arguments":["{}","cards.bought","cards.price"]}}"#, e.uri(AT));
    e.ask("workspace/executeCommand", &ask).unwrap();
    let said = wait(&mut e, done);
    let count = |c: &Json| get(c, "ended").as_arr().unwrap().len();
    assert_eq!(get(&said, "params/checks").as_arr().unwrap().iter().map(count).collect::<Vec<_>>(), [1, 1, 1]);
    // A text that has not been checked is known to have checks, and nothing of how they do.
    e.change(AT, &CARDS.replace("cups * 3", "cups * 4"));
    let said = wait(&mut e, done);
    assert_eq!(get(&said, "params/checks").as_arr().unwrap().iter().map(count).collect::<Vec<_>>(), [0, 0, 0]);
}

/// Where no check goes: each body and each choice, with the ways that were taken and those that were not.
#[test]
fn an_editor_shows_which_ways_no_check_went() {
    let mut e = whole("coverage", CARDS);
    e.shows(AT, &[RED]);
    let ask = format!(r#"{{"command":"spec-lang.cover","arguments":["{}"]}}"#, e.uri(AT));
    assert_eq!(e.ask("workspace/executeCommand", &ask).unwrap(), Json::Null);
    let said = wait(&mut e, |said| is_method(said, "spec-lang/coverage"));
    let points = get(&said, "params/files/0/points").as_arr().unwrap();
    let ways = |p: &Json, key: &str| -> String {
        get(p, key).as_arr().unwrap().iter().map(|w| w.as_str().unwrap()).collect::<Vec<_>>().join(" ")
    };
    let one = |p: &Json| {
        format!("{} {} [{}] [{}]", text(p, "what"), range(get(p, "range")), ways(p, "went"), ways(p, "missing"))
    };
    let found: Vec<String> = points.iter().map(one).collect();
    let has = |want: &str| assert!(found.iter().any(|f| f == want), "{want:?} in {found:#?}");
    has("body 6:5-6:8 [run] []");
    has("body 17:7-17:12 [run] []");
    has("if 17:36-17:45 [false] [true]");
    assert!(found.iter().any(|f| f.starts_with("guard 10:7-10:")), "{found:#?}");
}

#[test]
fn a_diagram_is_that_of_view() {
    let mut e = whole("diagram", CARDS);
    e.shows(AT, &[RED]);
    let mut drawn = |more: &str| {
        let ask = format!(r#"{{"command":"spec-lang.diagram","arguments":["{}",{more}]}}"#, e.uri(AT));
        e.ask("workspace/executeCommand", &ask)
    };
    let calls = drawn(r#""calls""#).unwrap();
    let nodes = get(&calls, "nodes").as_arr().unwrap();
    assert!(nodes.iter().any(|n| n.get("decl") == Some(&Json::from("cards.join"))), "{calls}");
    assert_eq!(text(&drawn(r#""sequence","cards.bought""#).unwrap(), "sequences/0/sequence"), "cards.bought");
    let refused = drawn(r#""pie""#).unwrap_err();
    assert!(text(&refused, "message").contains("unknown diagram kind `pie`"), "{refused}");
}

/// Checks can take long. What the text alone tells is shown before them.
#[test]
fn a_mistake_in_the_text_waits_for_no_check() {
    let unused = CARDS.replace("pub type Cup", "type Cup");
    let mut e = whole("at_once", &unused);
    let mut codes = || -> Vec<String> {
        let said = wait(&mut e, |said| is_method(said, "textDocument/publishDiagnostics"));
        let all = get(&said, "params/diagnostics").as_arr().unwrap();
        all.iter().map(|d| text(d, "code").to_string()).collect()
    };
    assert_eq!(codes(), ["W-LINT-UNUSED-DECL"]);
    while !codes().iter().any(|code| code == "F-LAW") {}
    // The hints are asked for again when the program is another, and not when a check has ended.
    let hints = e.asked.iter().filter(|asked| is_method(asked, "workspace/inlayHint/refresh")).count();
    assert_eq!(hints, 1);
}
