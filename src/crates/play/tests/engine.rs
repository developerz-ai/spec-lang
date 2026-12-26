//! What the page is told about a program: stages, results, replays, mends
//! and breaks, asserted on the JSON it reads.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_play::breaks::{breaks, tried};
use spec_lang_play::mends::mends;
use spec_lang_play::session::{Session, Source, open};
use spec_lang_wire::Json;

/// Money can be moved to where it came from, which makes some.
const PURSE: &str = "\
type Who = Ana | Bob;
state purse: Map[Who, Int];

@why(\"a purse starts with something in it\")
@uses(purse.write)
pub rule fill(who: Who, n: 1..=9) = { purse[who] = n; }

@why(\"coins move\")
@uses(purse.write)
@guard(from in purse and to in purse else NoPurse)
pub rule move(from: Who, to: Who) = {
  let a = purse[from];
  let b = purse[to];
  purse[from] = a - 1;
  purse[to] = b + 1;
}

law kept(t: Trace[move]) =
  t.steps.all(s => s.reply.is(Ok(_)) implies s.after.purse.values.sum() == s.before.purse.values.sum());

@cases(1 -> 2, 2 -> 4)
fn next(n: Int) -> Int = n + 1;

test small(n: 0..=99) = { assert next(n) < 10; }

@given(purse -> Map(Ana -> 2, Bob -> 0))
test one_coin_moves = {
  move(Ana, to: Bob);
  purse[Bob] -> 1;
}
";

fn files(text: &str) -> Vec<Source> {
    vec![("purse.slg".to_string(), text.to_string())]
}

fn session(text: &str) -> Session {
    let (session, opened) = open(&files(text));
    session.unwrap_or_else(|| panic!("{opened}"))
}

/// The value at a path: names, and indexes into lists.
fn at<'a>(json: &'a Json, path: &str) -> &'a Json {
    path.split('.').fold(json, |v, key| match v {
        Json::Obj(members) => members.get(key).unwrap_or_else(|| panic!("no {key} in {v}")),
        Json::Arr(items) => &items[key.parse::<usize>().unwrap()],
        _ => panic!("{key} of {v}"),
    })
}

fn text<'a>(json: &'a Json, path: &str) -> &'a str {
    match at(json, path) {
        Json::Str(s) => s,
        other => panic!("{path} is {other}"),
    }
}

fn list<'a>(json: &'a Json, path: &str) -> &'a [Json] {
    match at(json, path) {
        Json::Arr(items) => items,
        other => panic!("{path} is {other}"),
    }
}

/// `run` of the unit called `name`.
fn run(src: &str, name: &str) -> Json {
    let (session, opened) = open(&files(src));
    let unit = list(&opened, "units").iter().position(|u| text(u, "name") == name).unwrap();
    session.unwrap().run(unit, None)
}

#[test]
fn a_program_stops_at_the_stage_its_errors_are_in() {
    for (src, stage, code) in [
        ("rule x( = {}", "parse", "E-PARSE"),
        ("fn f() -> Int = y;", "check", "E-NAME-UNKNOWN"),
        ("state n: Int = 0;\n@uses(n.read)\npub rule up() = { n = n + 1; }", "check", "E-EFFECT-UNDECLARED"),
    ] {
        let (session, opened) = open(&files(src));
        assert!(session.is_none(), "{opened}");
        assert_eq!((text(&opened, "stage"), text(&opened, "diagnostics.0.code")), (stage, code), "{opened}");
        assert_eq!(text(&opened, "diagnostics.0.place.file"), "purse.slg");
    }
}

#[test]
fn a_program_that_reads_lists_what_checks_it() {
    let (_, opened) = open(&files(PURSE));
    let units: Vec<_> = list(&opened, "units").iter().map(|u| (text(u, "kind"), text(u, "decl"))).collect();
    let want =
        [("law", "purse.kept"), ("case", "purse.next"), ("property", "purse.small"), ("test", "purse.one_coin_moves")];
    assert_eq!(units, want);
}

#[test]
fn a_library_is_found_without_a_disk() {
    let src = "use cli;\n@why(\"greets\")\n@uses(out.write)\npub rule hi() = { out.line(\"hi\"); }\ntest greets = { hi(); assert out.text == \"hi\\n\"; }";
    let ran = run(src, "greets");
    assert_eq!(text(&ran, "checks.0.status"), "pass", "{ran}");
    // What the pretend holds is part of the world, once it holds something.
    let (_, opened) = open(&files(src));
    let replay = session(src).replay(list(&opened, "units").len() - 1);
    assert_eq!(list(&replay, "start").len(), 0);
    assert_eq!(text(&replay, "steps.0.world.0.rows.0.value.text"), "\"hi\"");
}

#[test]
fn a_broken_law_replays_to_the_step_that_breaks_it() {
    let ran = run(PURSE, "kept");
    assert_eq!(text(&ran, "checks.0.status"), "fail");
    let steps = list(&ran, "replay.steps");
    let (last, before) = steps.split_last().unwrap();
    assert_eq!(at(last, "broke"), &Json::Bool(true));
    assert!(before.iter().all(|s| at(s, "broke") == &Json::Bool(false)));
    // The smallest way is to move a coin to the purse it is in: the call is named without the only module.
    let call = text(last, "call");
    assert!(call == "move(Ana, to: Ana)" || call == "move(Bob, to: Bob)", "{call}");
    // Inside it, the last write is the one that makes the coin.
    let inside: Vec<_> = list(last, "inside").iter().map(|l| text(l, "text")).collect();
    assert_eq!(inside[3], "purse[to] = b + 1;");
    assert_eq!(
        text(last, "inside.0.bound"),
        format!("a = {}", text(last, "inside.1.bound").trim_start_matches("b = "))
    );
    assert_eq!(at(last, "inside.3.world"), at(last, "world"));
}

#[test]
fn a_call_that_fails_inside_shows_the_statement_that_failed() {
    let src = "state n: Map[Int, Int];\nrule up() = { let a = 1; n[a] = n[a] + 1; let b = 2; }\ntest t = { up() -> fail Missing; }";
    let replay = session(src).replay(0);
    let inside = list(&replay, "steps.0.inside");
    assert_eq!(inside.len(), 2, "{replay}");
    assert_eq!((text(&inside[0], "bound"), text(&inside[1], "failed")), ("a = 1", "fail Missing"));
    assert_eq!(text(&replay, "steps.0.reply.text"), "fail Missing");
}

#[test]
fn a_broken_law_says_which_claim_is_false_and_what_its_sides_are() {
    let ran = run(PURSE, "kept");
    let calls = list(&ran, "replay.steps").len();
    let why = at(&ran, "replay.why");
    assert_eq!(text(why, "claim"), "s.after.purse.values.sum() == s.before.purse.values.sum()");
    assert_eq!(text(why, "given.0"), "s.reply.is(Ok(_))");
    // Calls are counted from the first one, the ones that lead to the trace included.
    assert_eq!((text(why, "at.0.name"), at(why, "at.0.step")), ("s", &Json::Int(calls as i128)));
    let side = |i: usize| text(why, &format!("sides.{i}.value")).parse::<i64>().unwrap();
    assert_eq!(side(0), side(1) + 1);
}

#[test]
fn a_few_traces_find_what_all_of_them_would() {
    let (session, _) = open(&files(PURSE));
    let session = session.unwrap();
    let (few, all) = (session.run(0, Some(8)), session.run(0, None));
    assert_eq!(at(&few, "replay"), at(&all, "replay"));
}

#[test]
fn a_property_replays_with_its_smallest_arguments() {
    let ran = run(PURSE, "small");
    assert_eq!((text(&ran, "replay.with.0.name"), text(&ran, "replay.with.0.text")), ("n", "9"));
    assert_eq!(text(&ran, "replay.steps.0.call"), "assert next(n) < 10");
}

#[test]
fn a_table_reports_each_row() {
    let ran = run(PURSE, "next");
    let rows: Vec<_> = list(&ran, "checks").iter().map(|c| (text(c, "label"), text(c, "status"))).collect();
    assert_eq!(rows, [("1 -> 2", "pass"), ("2 -> 4", "fail")]);
    assert_eq!(text(&ran, "checks.1.diagnostic.found"), "3");
}

#[test]
fn a_test_that_holds_can_be_stepped_through() {
    let replay = session(PURSE).replay(3);
    assert_eq!(text(&replay, "from"), "given");
    let calls: Vec<_> = list(&replay, "steps").iter().map(|s| text(s, "call")).collect();
    assert_eq!(calls, ["move(Ana, to: Bob)", "purse[Bob] -> 1"]);
    let coins =
        |world: &str| (0..2).map(|i| text(&replay, &format!("{world}.0.rows.{i}.value.text"))).collect::<Vec<_>>();
    assert_eq!((coins("start"), coins("steps.0.world")), (vec!["2", "0"], vec!["1", "1"]));
    // A law that holds has no one run to show.
    assert_eq!(
        session("law none(t: Trace[a]) = t.steps.all(s => s.after == s.before);\nrule a() = { }").replay(0),
        Json::Null
    );
}

/// The checks that do not pass: the name of the unit, and which of its checks.
fn red(session: &Session, opened: &Json) -> Vec<(String, usize)> {
    let of = |(i, unit): (usize, &Json)| {
        let ran = session.run(i, None);
        let statuses: Vec<_> = list(&ran, "checks").iter().map(|c| text(c, "status") != "pass").collect();
        let is_red = statuses.into_iter().enumerate().filter(|(_, is_red)| *is_red);
        is_red.map(|(n, _)| (text(unit, "name").to_string(), n)).collect::<Vec<_>>()
    };
    list(opened, "units").iter().enumerate().flat_map(of).collect()
}

#[test]
fn a_wrong_edit_is_caught_when_a_check_that_was_green_fails() {
    // With `or` for `and` nothing says what `x` is.
    const LARGE: &str =
        "fn large(n: Option[Int]) -> Bool = n.is(Some(x)) and x > 1;\ntest two = { assert large(Some(2)); }\n";
    for (src, want) in [
        (LARGE, vec!["refused", "unseen"]),
        (PURSE, vec!["unseen", "unseen", "unseen", "caught", "unseen", "unseen", "caught", "caught"]),
    ] {
        let (Some(before), opened) = open(&files(src)) else { panic!("it loads") };
        let was_red = red(&before, &opened);
        let Json::Arr(all) = breaks(&before) else { panic!("a list") };
        let truth = |b: &Json| {
            let Json::Int(from) = at(b, "edits.0.place.from") else { panic!("{b}") };
            let Json::Int(to) = at(b, "edits.0.place.to") else { panic!("{b}") };
            let mut edited = src.to_string();
            edited.replace_range(*from as usize..*to as usize, text(b, "edits.0.text"));
            let (Some(after), opened) = open(&files(&edited)) else { return "refused" };
            if red(&after, &opened).iter().any(|check| !was_red.contains(check)) { "caught" } else { "unseen" }
        };
        let came: Vec<_> = (0..all.len()).map(|i| tried(&files(src), &before, i)).collect();
        assert_eq!(came, want.into_iter().map(Json::from).collect::<Vec<_>>());
        assert_eq!(came, all.iter().map(|b| truth(b).into()).collect::<Vec<Json>>());
        assert_eq!(tried(&files(src), &before, all.len()), Json::Null);
    }
}

/// The programs of `hidden/` make values with a label when they run: `zzqq` and `62710561` stand in no line of theirs.
/// The edits that `mends` offers for the unit called `name`, each as what it does and the text it leaves.
fn mended(src: &str, name: &str) -> Vec<(String, String)> {
    let (session, opened) = open(&files(src));
    let unit = list(&opened, "units").iter().position(|u| text(u, "name") == name).unwrap();
    let found = mends(&files(src), &session.unwrap(), unit);
    let Json::Arr(found) = found else { panic!("{found}") };
    let applied = |fix: &Json| {
        let offset = |key: &str| at(fix, &format!("edits.0.place.{key}")).to_string().parse::<usize>().unwrap();
        [&src[..offset("from")], text(fix, "edits.0.text"), &src[offset("to")..]].concat()
    };
    found.iter().map(|fix| (text(fix, "does").to_string(), applied(fix))).collect()
}

#[test]
fn a_mend_makes_the_check_green_and_breaks_nothing() {
    let guard = mended(PURSE, "kept");
    assert_eq!(guard.len(), 1, "{guard:?}");
    assert_eq!(guard[0].0, "`@guard(from != to else SameWho)`, a new clause of purse.move");
    assert!(run(&guard[0].1, "kept").to_string().contains("\"status\":\"pass\""), "{}", guard[0].1);
    // Both rows of the table are of `n + 1`, and one of them holds.
    assert_eq!(mended(PURSE, "next"), []);
    assert_eq!(mended(PURSE, "one_coin_moves"), [], "it holds");
    let off = "fn past(n: Int) -> Bool = n > 9;\ntest ten = { assert past(10) and not past(8); assert past(9); }\n";
    assert_eq!(mended(off, "ten")[0].0, "`>=` for `>` in purse.past");
}

#[test]
fn a_value_with_a_label_is_not_on_the_page() {
    let marked = |json: &Json| ["zzqq", "6271056"].iter().any(|mark| json.to_string().contains(mark));
    for src in [
        include_str!("../../cli/tests/hidden/inside/main.slg"),
        include_str!("../../cli/tests/hidden/outside/main.slg"),
    ] {
        let hidden = session(src);
        let plain = session(&src.replace("@secret", "").replace("@pii", ""));
        let all = |s: &Session| (0..s.units()).flat_map(|u| [s.run(u, Some(8)), s.replay(u)]).collect::<Vec<_>>();
        assert!(all(&plain).iter().any(marked));
        for json in all(&hidden) {
            assert!(!marked(&json), "{json}");
        }
    }
}
