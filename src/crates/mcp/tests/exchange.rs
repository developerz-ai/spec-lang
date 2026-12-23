//! Whole exchanges with the server, in each era of the protocol, on a small project of its own.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_cache::Store;
use spec_lang_wire::{Json, Object};
use std::io::Cursor;
use std::path::{Path, PathBuf};

const COUNT: &str = "\
state count: Int = 0;

rule more() = {
  count = count + 1;
}

test one = {
  more();
  assert count == 1;
}
";

fn project(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), source).unwrap();
    dir
}

/// Everything the server says to these lines.
fn exchange(dir: &Path, lines: &[String]) -> Vec<Json> {
    let mut out = Vec::new();
    let input = Cursor::new(lines.join("\n").into_bytes());
    spec_lang_mcp::serve(dir.to_path_buf(), Store::Off, input, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.is_empty() || text.ends_with('\n'));
    text.lines().map(|line| Json::parse(line).unwrap()).collect()
}

/// A request of the era in which each one says its version.
fn request(id: u32, method: &str, params: &str) -> String {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let params = if params.is_empty() { String::new() } else { format!("{params},") };
    format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{{params}{meta}}}}}"#)
}

fn call(id: u32, tool: &str, arguments: &str) -> String {
    request(id, "tools/call", &format!(r#""name":"{tool}","arguments":{arguments}"#))
}

fn get<'a>(json: &'a Json, path: &str) -> &'a Json {
    path.split('/').fold(json, |j, key| {
        let found = key.parse::<usize>().map_or_else(|_| j.get(key), |i| j.as_arr().and_then(|a| a.get(i)));
        found.unwrap_or_else(|| panic!("no {key} of {path} in {json}"))
    })
}

fn text<'a>(json: &'a Json, path: &str) -> &'a str {
    get(json, path).as_str().unwrap_or_else(|| panic!("{path} is no text in {json}"))
}

fn names(json: &Json) -> Vec<&str> {
    json.as_obj().into_iter().flat_map(Object::iter).map(|(key, _)| key).collect()
}

#[test]
fn a_client_that_says_its_version_each_time() {
    let dir = project("stateless", COUNT);
    let said = exchange(
        &dir,
        &[
            request(1, "server/discover", ""),
            request(2, "tools/list", ""),
            call(3, "view", r#"{"decl":"more"}"#),
            call(
                4,
                "edit",
                r#"{"edits":[{"op":"replace","target":"more","at":"body","with":"{ count = count + 2; }"}]}"#,
            ),
            call(5, "test", "{}"),
            r#"{"jsonrpc":"2.0","method":"notifications/anything"}"#.into(),
        ],
    );
    assert_eq!(said.len(), 5, "a notification has no answer");
    for (i, reply) in (1..).zip(&said) {
        assert_eq!((names(reply), get(reply, "id")), (vec!["jsonrpc", "id", "result"], &Json::from(i)));
        assert_eq!(text(reply, "result/resultType"), "complete");
        let server = get(reply, "result/_meta").get("io.modelcontextprotocol/serverInfo").unwrap();
        assert_eq!(text(server, "name"), "spec-lang");
    }
    assert_eq!(get(&said[0], "result/supportedVersions/0"), &Json::from("2026-07-28"));
    for cacheable in &said[..2] {
        assert_eq!(text(cacheable, "result/cacheScope"), "public");
        assert!(get(cacheable, "result/ttlMs").as_int().is_some());
    }
    let tools: Vec<&str> = get(&said[1], "result/tools").as_arr().unwrap().iter().map(|t| text(t, "name")).collect();
    assert_eq!(tools, ["view", "edit", "test", "build", "diff", "land", "story", "edges", "ask"]);
    let view = get(&said[2], "result/structuredContent");
    assert_eq!(text(view, "result/source"), "rule more() = {\n  count = count + 1;\n}");
    assert!(text(view, "result/handle").starts_with("w:"));
    // A red check is news: the call did what it was asked.
    let edit = get(&said[3], "result");
    assert_eq!(get(edit, "isError"), &Json::from(false));
    assert_eq!(get(edit, "structuredContent/result/written"), &Json::from(true));
    assert_eq!(get(edit, "structuredContent/result/checks/failed"), &Json::from(1));
    assert!(std::fs::read_to_string(dir.join("m.slg")).unwrap().contains("count + 2"));
    let test = get(&said[4], "result/structuredContent");
    assert_eq!(get(test, "result/counts/failed"), &Json::from(1));
    let found = get(test, "result/red/0/diagnostic").as_int().unwrap();
    assert_eq!(text(test, &format!("diagnostics/{found}/code")), "F-TEST");
    // The same in a text, for a client that shows nothing else.
    assert_eq!(&Json::parse(text(&said[4], "result/content/0/text")).unwrap(), test);
}

#[test]
fn a_client_that_shakes_hands() {
    let dir = project("handshake", COUNT);
    let hello = r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"c","version":"1"}}}"#;
    let said = exchange(
        &dir,
        &[
            r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#.into(),
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.into(),
            hello.into(),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.into(),
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.into(),
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"test"}}"#.into(),
            r#"{"jsonrpc":"2.0","id":4,"method":"server/discover"}"#.into(),
        ],
    );
    assert_eq!(names(get(&said[0], "result")), Vec::<&str>::new());
    assert_eq!(get(&said[1], "error/code"), &Json::from(-32602), "it says no version and has not begun");
    // The one it speaks: the client goes on or goes away.
    assert_eq!((text(&said[2], "id"), text(&said[2], "result/protocolVersion")), ("a", "2025-11-25"));
    assert_eq!(get(&said[3], "result/tools").as_arr().unwrap().len(), 9);
    assert_eq!(get(&said[4], "result/structuredContent/ok"), &Json::from(true));
    assert!(get(&said[4], "result").get("resultType").is_none());
    assert_eq!(get(&said[5], "error/code"), &Json::from(-32601));
}

#[test]
fn what_is_no_request_of_the_protocol_has_its_error() {
    let dir = project("faults", COUNT);
    let meta = |version: &str, more: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/list","params":{{"_meta":{{"io.modelcontextprotocol/protocolVersion":"{version}"{more}}}}}}}"#
        )
    };
    let cases = [
        ("{".to_string(), -32700, false),
        ("[]".into(), -32600, false),
        (r#"{"jsonrpc":"2.0","id":7}"#.into(), -32600, true),
        (r#"{"jsonrpc":"2.0","id":null,"method":"tools/list"}"#.into(), -32600, false),
        (r#"{"jsonrpc":"2.0","id":7,"method":"tools/list","params":[]}"#.into(), -32600, true),
        (meta("2026-07-28", ""), -32602, true),
        (meta("1900-01-01", r#","io.modelcontextprotocol/clientCapabilities":{}"#), -32022, true),
        (request(7, "resources/list", ""), -32601, true),
        (request(7, "initialize", ""), -32601, true),
        (call(7, "merge", "{}"), -32602, true),
        (call(7, "test", "[]"), -32602, true),
    ];
    for (line, code, has_id) in &cases {
        let said = exchange(&dir, std::slice::from_ref(line));
        assert_eq!(said.len(), 1, "{line}");
        assert_eq!((get(&said[0], "error/code"), said[0].get("id").is_some()), (&Json::from(*code), *has_id), "{line}");
    }
    let said = exchange(&dir, &[cases[6].0.clone()]);
    assert_eq!(text(&said[0], "error/data/requested"), "1900-01-01");
    assert_eq!(text(&said[0], "error/data/supported/0"), "2026-07-28");
    // An answer to a request it never made, and an empty line.
    assert!(exchange(&dir, &[r#"{"jsonrpc":"2.0","id":1,"result":{}}"#.into(), String::new()]).is_empty());
}

/// The unwritten edits of a session against the program as it is on disk.
#[test]
fn a_session_shows_what_its_edits_do_before_they_are_written() {
    let dir = project("diff", COUNT);
    let edit = r#"{"session":"a","edits":[{"op":"replace","target":"more","with":"rule more() = {\n  count = count + 2;\n}"}]}"#;
    let said = exchange(
        &dir,
        &[
            call(1, "view", r#"{"session":"a","decl":"more"}"#),
            call(2, "edit", edit),
            call(3, "diff", r#"{"session":"a","old":"m.slg","story":true}"#),
        ],
    );
    let result = get(&said[2], "result/structuredContent/result");
    assert_eq!(text(result, "changed/0/decl"), "m.more", "{}", said[2]);
    let witness = get(result, "changed/0/witnesses/0");
    assert_eq!((text(witness, "asks"), text(witness, "old"), text(witness, "new")), ("more()", "ok", "ok"));
    let differs = get(witness, "differs/0");
    assert_eq!((text(differs, "what"), text(differs, "old"), text(differs, "new")), ("count", "1", "2"));
    assert_eq!((text(witness, "story/now"), text(witness, "story/was")), ("count is 2", "count is 1"));
    assert_eq!(text(witness, "story/test/edits/0/target"), "m");
}

#[test]
fn a_check_is_told_to_whoever_asks_the_model() {
    let said = exchange(&project("story", COUNT), &[call(1, "story", r#"{"only":["one"]}"#)]);
    let story = get(&said[0], "result/structuredContent/result/stories/0");
    assert_eq!((text(story, "check"), text(story, "ends")), ("m.one", "It holds."));
    assert_eq!((text(story, "lines/0/text"), text(story, "lines/1/text")), ("somebody does \"more\"", "count is 1"));
    assert!(text(story, "diagram").starts_with("sequenceDiagram\n"));
}

/// A model reads these, so each says what to do instead.
#[test]
fn a_call_that_cannot_be_carried_out_is_an_error_of_the_tool() {
    let dir = project("wrong", COUNT);
    let cases = [
        ("test", r#"{"runs":0}"#, "`runs` is 1 or more"),
        ("test", r#"{"fast":true}"#, "there is no `fast`: it takes session, only, since, all,"),
        ("edit", r#"{"edits":[{"op":"delete","target":"more"}]}"#, "`edits[0].op` is one of replace, add,"),
        ("edit", r#"{"edits":[{"op":"remove"}]}"#, "`edits[0].target` is missing"),
        ("edit", r#"{"edits":[{"op":"replace","target":"more"}]}"#, "edits[0]: `replace` needs `with`"),
        ("edit", r#"{"reads":{"more":7},"edits":[]}"#, "`reads.more` is a text"),
        ("edit", r#"{}"#, "without a `session` there is only the change to make: `edits`"),
        ("edit", r#"{"session":"a","undo":1}"#, "there is no session `a` here"),
        ("edit", r#"{"edits":[{"op":"remove","target":"mroe"}]}"#, "the nearest is `more`"),
        ("view", r#"{"decl":"more","as":"pseudo"}"#, "`decl` and `as` are two questions"),
        ("view", r#"{"decl":"nothing"}"#, "`nothing` names nothing in this program"),
        ("view", r#"{"as":"diagram"}"#, "needs a `kind`"),
        ("view", r#"{"handle":"o:12"}"#, "no text `o:12` here"),
        ("diff", r#"{"old":"no/such/thing"}"#, "`no/such/thing` is no path, and as a commit: "),
        ("diff", r#"{"old":"m.slg","only":["nothing"]}"#, "nothing"),
        ("land", r#"{"base":"no-such-branch"}"#, "`no-such-branch` is no commit of the repository of "),
        ("story", r#"{"only":[]}"#, "say whose checks to tell: `only`"),
        ("story", r#"{"only":["nothing"]}"#, "`nothing` names nothing in this program"),
        ("edges", r#"{}"#, "`decl` is missing"),
        ("edges", r#"{"decl":"count"}"#, "`count` is a state: edges are of a fn or a rule"),
        ("ask", r#"{"only":["nothing"]}"#, "`nothing` names nothing in this program"),
        ("build", r#"{"out":"../elsewhere"}"#, "`out` is a directory below the project"),
        ("build", r#"{"out":"/tmp"}"#, "`out` is a directory below the project"),
        ("build", r#"{}"#, "the program has no app"),
    ];
    for (tool, arguments, why) in cases {
        let said = exchange(&dir, &[call(1, tool, arguments)]);
        assert_eq!(get(&said[0], "result/isError"), &Json::from(true), "{tool} {arguments}: {}", said[0]);
        let shown = text(&said[0], "result/content/0/text");
        assert!(shown.contains(why), "{tool} {arguments}: {shown}");
    }
    assert_eq!(std::fs::read_to_string(dir.join("m.slg")).unwrap(), COUNT);
}

/// Edits of a session build on each other, `view`, `test` see them, and they reach the disk when asked to. Another
/// session, and a call without one, see the disk.
#[test]
fn a_session_lives_between_calls() {
    let dir = project("session", COUNT);
    let edit = |id: u32, session: &str, more: &str| call(id, "edit", &format!(r#"{{"session":"{session}",{more}}}"#));
    let two = r#""edits":[{"op":"replace","target":"more","at":"body","with":"{ count = count + 2; }"}]"#;
    let fix = r#""edits":[{"op":"replace","target":"one","at":"body.stmt[1]","with":"assert count == 2;"}]"#;
    let said = exchange(
        &dir,
        &[
            edit(1, "a", two),
            call(2, "view", r#"{"decl":"more","session":"a"}"#),
            call(3, "view", r#"{"decl":"more"}"#),
            call(4, "view", r#"{"decl":"more","session":"b"}"#),
            edit(5, "a", fix),
            call(6, "test", r#"{"session":"a"}"#),
            edit(7, "a", r#""undo":1"#),
            edit(8, "a", &format!(r#"{fix},"write":true"#)),
            call(9, "test", "{}"),
        ],
    );
    let result = |i: usize| get(&said[i - 1], "result/structuredContent/result");
    assert_eq!(get(result(1), "written"), &Json::from(false));
    let has_two = |i: usize| text(result(i), "source").contains("+ 2");
    assert_eq!((has_two(2), has_two(3), has_two(4)), (true, false, false));
    assert_eq!(get(result(6), "counts/passed"), &Json::from(1));
    assert_eq!(get(result(7), "session/edits"), &Json::from(1));
    assert_eq!(get(result(8), "written"), &Json::from(true));
    assert_eq!(get(result(9), "counts/passed"), &Json::from(1));
    assert_eq!(
        std::fs::read_to_string(dir.join("m.slg")).unwrap(),
        COUNT.replace("+ 1", "+ 2").replace("== 1", "== 2")
    );
}

/// A long text comes in pieces, and the pieces are all of it; many diagnostics are counted when they are not shown.
#[test]
fn no_reply_is_longer_than_a_model_can_take_in() {
    let many: String = (0..900).map(|i| format!("fn f{i}(n: Int) -> Int = n + {i};\n\n")).collect();
    let dir = project("long", &many);
    let said = exchange(&dir, &[call(1, "view", r#"{"as":"pseudo"}"#)]);
    let long = get(&said[0], "result/structuredContent/result/text");
    let bytes = usize::try_from(get(long, "bytes").as_int().unwrap()).unwrap();
    // The server that kept it has ended, so one exchange asks again for it and for every piece.
    let handle = text(long, "handle");
    let mut lines = vec![call(1, "view", r#"{"as":"pseudo"}"#)];
    let starts = (0..bytes).step_by(16 * 1024);
    lines.extend(
        (2..).zip(starts).map(|(id, from)| call(id, "view", &format!(r#"{{"handle":"{handle}","from":{from}}}"#))),
    );
    let said = exchange(&dir, &lines);
    let pieces: String = said[1..].iter().map(|s| text(s, "result/structuredContent/text")).collect();
    assert_eq!(pieces.len(), bytes);
    assert!(pieces.contains("f899"));
    assert!(get(said.last().unwrap(), "result/structuredContent").get("next").is_none());

    let wrong: String = (0..900).map(|i| format!("fn f{i}(n: Int) -> Int = m + {i};\n\n")).collect();
    let dir = project("many", &wrong);
    let said = exchange(&dir, &[call(1, "test", "{}")]);
    let reply = get(&said[0], "result/structuredContent");
    let shown = get(reply, "diagnostics").as_arr().unwrap().len();
    let left_out = usize::try_from(get(reply, "diagnosticsLeftOut").as_int().unwrap()).unwrap();
    assert_eq!(shown + left_out, 900);
    let size = reply.to_string().len();
    assert!(size < 32 * 1024, "{size} bytes, {shown} shown");
}

/// A red check comes with the edit that mends it, in a session too, where the program is not on disk.
#[test]
fn what_mends_a_check_and_some_checks_alone() {
    let dir = project(
        "mends",
        "fn price(n: Int) -> Int = n * 9;\ntest ten = { assert price(10) == 90; }\ntest none = { assert price(0) == 0; }\n",
    );
    let wrong =
        r#"{"session":"a","edits":[{"op":"replace","target":"m.price","with":"fn price(n: Int) -> Int = n * 8;"}]}"#;
    let said = exchange(
        &dir,
        &[
            call(1, "edit", wrong),
            call(2, "test", r#"{"session":"a"}"#),
            call(3, "test", r#"{"session":"a","only":["m.none"]}"#),
            call(4, "test", r#"{"only":["m.nothing"]}"#),
            call(5, "test", "{}"),
        ],
    );
    let does = |answer: &Json| {
        let first = get(answer, "result/structuredContent/diagnostics").as_arr().unwrap()[0].clone();
        get(&first, "fixes").as_arr().unwrap()[0].get("does").unwrap().as_str().unwrap().to_string()
    };
    assert_eq!(
        (does(&said[0]).as_str(), does(&said[1]).as_str()),
        ("`9` for `8` in m.price", "`9` for `8` in m.price")
    );
    let counts = |answer: &Json| get(answer, "result/structuredContent/result/counts").to_string();
    assert_eq!(counts(&said[2]), r#"{"passed":1,"failed":0,"blocked":0,"notChosen":1}"#);
    assert_eq!(get(&said[3], "result/isError"), &Json::Bool(true), "{}", said[3]);
    assert_eq!(counts(&said[4]), r#"{"passed":2,"failed":0,"blocked":0}"#, "nothing was written");
}
