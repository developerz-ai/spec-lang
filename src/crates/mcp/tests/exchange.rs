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

/// What a tool said, and whether it is an error of the tool.
fn told(answer: &Json) -> (&str, bool) {
    (text(answer, "result/content/0/text"), get(answer, "result/isError").as_bool().unwrap())
}

/// The first call of `edit` that a reply offers with these words behind it.
fn fix_of(said: &str, does: &str) -> String {
    let line = said.lines().find(|l| l.contains("edit {\"fix\"") && l.contains(does));
    let line = line.unwrap_or_else(|| panic!("no fix that does {does} in:\n{said}"));
    line.split_once("edit ").unwrap().1.split_once('}').unwrap().0.to_string() + "}"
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
            call(3, "view", r#"{"name":"more"}"#),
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
    assert_eq!(
        tools,
        ["explain", "view", "edit", "test", "edges", "fill", "ask", "laws", "diff", "land", "story", "build"]
    );
    let (view, _) = told(&said[2]);
    assert!(view.contains("  rule more() = {\n    count = count + 1;\n  }\n") && view.contains("handle: w:"), "{view}");
    // A red check is news: the call did what it was asked.
    let (edit, failed) = told(&said[3]);
    assert!(!failed && edit.starts_with("written; of the checks that read what changed: 1 failed\n"), "{edit}");
    assert!(std::fs::read_to_string(dir.join("m.slg")).unwrap().contains("count + 2"));
    let (test, failed) = told(&said[4]);
    assert!(!failed && test.starts_with("1 failed\n\nF-TEST m.one body.stmt[1], m.slg:9: "), "{test}");
    // Once: a client that shows both would show it twice.
    assert!(get(&said[4], "result").get("structuredContent").is_none());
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
    assert_eq!(get(&said[3], "result/tools").as_arr().unwrap().len(), 12);
    assert_eq!(told(&said[4]), ("1 passed\n", false));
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
        (request(7, "logging/setLevel", ""), -32601, true),
        (request(7, "resources/read", r#""uri":"spec-lang://nothing""#), -32602, true),
        (request(7, "resources/read", r#""uri":"spec-lang://program/nothing""#), -32602, true),
        (request(7, "prompts/get", r#""name":"nothing""#), -32602, true),
        (request(7, "prompts/get", r#""name":"hold""#), -32602, true),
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

/// The card, the lessons and the program have an address; what changes with an edit is not kept by a client.
#[test]
fn a_client_puts_the_language_and_the_program_before_a_model() {
    let dir = project("resources", COUNT);
    let read = |id: u32, uri: &str| request(id, "resources/read", &format!(r#""uri":"{uri}""#));
    let said = exchange(
        &dir,
        &[
            request(1, "resources/list", ""),
            request(2, "resources/templates/list", ""),
            read(3, "spec-lang://card"),
            read(4, "spec-lang://explain/language"),
            read(5, "spec-lang://program"),
            read(6, "spec-lang://program/more"),
            read(7, "spec-lang://explain/%40guard"),
            request(8, "prompts/list", ""),
            request(9, "prompts/get", r#""name":"hold","arguments":{"law":"never_below"}"#),
            request(10, "prompts/get", r#""name":"review""#),
        ],
    );
    let uris: Vec<&str> = get(&said[0], "result/resources").as_arr().unwrap().iter().map(|r| text(r, "uri")).collect();
    assert_eq!(uris, ["spec-lang://card", "spec-lang://explain/language", "spec-lang://program"]);
    assert_eq!(get(&said[1], "result/resourceTemplates").as_arr().unwrap().len(), 2);
    let content = |i: usize| text(&said[i], "result/contents/0/text");
    assert!(content(2).starts_with("# Language card\n") && content(3).contains("cup_price.slg:"), "{}", content(3));
    assert!(content(4).contains("m: rule more()"), "{}", content(4));
    assert!(content(5).contains("count = count + 1;") && content(6).starts_with("@guard: "), "{}", content(6));
    let scopes = [2, 4, 5, 6].map(|i| text(&said[i], "result/cacheScope"));
    assert_eq!(scopes, ["public", "private", "private", "public"]);
    let prompts = get(&said[7], "result/prompts").as_arr().unwrap();
    assert_eq!(prompts.iter().map(|p| text(p, "name")).collect::<Vec<_>>(), ["write", "hold", "review"]);
    assert!(prompts.iter().all(|p| p.get("text").is_none()), "a list says what there is");
    let asked = |i: usize| text(&said[i], "result/messages/0/content/text");
    assert!(asked(8).starts_with("The check `never_below` of this"), "{}", asked(8));
    assert!(asked(9).contains("since `HEAD`") && !asked(9).contains('{'), "{}", asked(9));
}

/// What a reply offers can be done by what stands in it, also when the program does not check yet.
#[test]
fn a_fix_is_a_call() {
    let dir = project("fix", "state count: Int = 0;\n\npub rule more() = {\n  count += 1;\n}\n");
    let test = || call(1, "test", "{}");
    let mut turns = 0;
    loop {
        let first = exchange(&dir, &[test()]);
        let (said, _) = told(&first[0]);
        let Some(line) = said.lines().find(|l| l.contains("edit {\"fix\"")) else { break };
        let fix = fix_of(said, line.rsplit("  ").next().unwrap());
        // A process that ends forgets, so what it offered is asked of the one that did.
        let both = exchange(&dir, &[test(), call(2, "edit", &fix)]);
        assert!(!told(&both[1]).1, "{fix}: {}", told(&both[1]).0);
        turns += 1;
        assert!(turns < 6, "it goes round in a circle: {said}");
    }
    let mended = std::fs::read_to_string(dir.join("m.slg")).unwrap();
    assert!(mended.contains("count = count + 1;") && mended.contains("@uses(count.write)"), "{mended}");
    let said = exchange(&dir, &[call(1, "edit", r#"{"fix":"o:000000000000"}"#)]);
    assert_eq!(
        told(&said[0]),
        ("no reply of this process offers a fix `o:000000000000`: `test` says what there is to fix", true)
    );
}

/// A word of another language leads to the one that is meant.
#[test]
fn a_word_is_explained() {
    let dir = project("explain", COUNT);
    let explain = |id: u32, topic: &str| call(id, "explain", &format!(r#"{{"topic":"{topic}"}}"#));
    let said =
        exchange(&dir, &[explain(1, "class"), explain(2, "E-OPEN"), explain(3, "xyzzy"), call(4, "explain", "{}")]);
    assert!(told(&said[0]).0.starts_with("class: another word for what is here `record`: "), "{}", told(&said[0]).0);
    assert!(told(&said[1]).0.starts_with("E-OPEN: "), "{}", told(&said[1]).0);
    assert_eq!(told(&said[2]), ("nothing is called `xyzzy`: `explain {}` says what there is", true));
    assert!(!told(&said[3]).0.contains("spec-lang explain"), "that is a command: {}", told(&said[3]).0);
}

/// The unwritten edits of a session against the program as it is on disk.
#[test]
fn a_session_shows_what_its_edits_do_before_they_are_written() {
    let dir = project("diff", COUNT);
    let edit = r#"{"session":"a","edits":[{"op":"replace","target":"more","with":"rule more() = {\n  count = count + 2;\n}"}]}"#;
    let said = exchange(
        &dir,
        &[
            call(1, "view", r#"{"session":"a","name":"more"}"#),
            call(2, "edit", edit),
            call(3, "diff", r#"{"session":"a","old":"m.slg","story":true}"#),
        ],
    );
    let (edited, _) = told(&said[1]);
    assert!(edited.contains("session a: 1 not on disk yet: edit {\"session\":\"a\",\"write\":true}"), "{edited}");
    let (diff, _) = told(&said[2]);
    for says in ["m.more", "asks: more()", "what: count", "now: count is 2", "was: count is 1"] {
        assert!(diff.contains(says), "{says} is not in:\n{diff}");
    }
}

#[test]
fn a_check_is_told_to_whoever_asks_the_model() {
    let said = exchange(&project("story", COUNT), &[call(1, "story", r#"{"only":["one"]}"#)]);
    let (story, _) = told(&said[0]);
    for says in ["m.one", "somebody does \"more\"", "count is 1", "It holds.", "sequenceDiagram\n"] {
        assert!(story.contains(says), "{says} is not in:\n{story}");
    }
}

/// What a hole may be, and the call that writes it.
#[test]
fn a_hole_is_filled_by_an_edit() {
    let dir = project("fill", "@cases((2) -> 4, (5) -> 10)\nfn twice(n: Int) -> Int = ?twice;\n");
    let said = exchange(&dir, &[call(1, "fill", "{}")]);
    let (found, failed) = told(&said[0]);
    assert!(!failed && found.starts_with("?twice: Int in m.twice\n1. n + n\n  2 checks pass"), "{found}");
    // A handle lives as long as the process that gave it.
    let edit = call(2, "edit", &fix_of(found, ""));
    assert!(!told(&exchange(&dir, &[call(1, "fill", "{}"), edit])[1]).1);
    assert!(std::fs::read_to_string(dir.join("m.slg")).unwrap().contains("fn twice(n: Int) -> Int = n + n;"));
}

#[test]
fn a_law_that_is_offered_is_added_by_one_call() {
    let source = "type Jar = Open | Shut;\nstate jar: Jar = Open;\n\
        rule shut() = { jar = Shut; }\nrule open() = { if jar == Open { jar = Open; } }\n";
    let dir = project("laws", source);
    let said = exchange(&dir, &[call(1, "laws", "{}")]);
    let (found, failed) = told(&said[0]);
    assert!(!failed && found.contains("1. jar that is shut stays as it is for ever"), "{found}");
    let yes = found.lines().find_map(|line| line.trim().strip_prefix("yes: edit ")).unwrap();
    assert!(!told(&exchange(&dir, &[call(1, "laws", "{}"), call(2, "edit", yes)])[1]).1);
    assert!(std::fs::read_to_string(dir.join("m.slg")).unwrap().contains("law shut_is_final(t: Trace[jar])"));
}

/// A model reads these, so each says what to do instead.
#[test]
fn a_call_that_cannot_be_carried_out_is_an_error_of_the_tool() {
    let dir = project("wrong", COUNT);
    let cases = [
        ("test", r#"{"runs":0}"#, "`runs` is 1 or more"),
        ("test", r#"{"fast":true}"#, "there is no `fast`: it takes only, since, fail_fast, seed,"),
        ("edit", r#"{"edits":[{"op":"delete","target":"more"}]}"#, "`edits[0].op` is one of replace, add,"),
        ("edit", r#"{"edits":[{"op":"remove"}]}"#, "`edits[0].target` is missing"),
        ("edit", r#"{"edits":[{"op":"replace","target":"more"}]}"#, "edits[0]: `replace` needs `with`"),
        ("edit", r#"{"reads":{"more":7},"edits":[]}"#, "`reads.more` is a text"),
        ("edit", r#"{}"#, "without a `session` there is only the change to make: `edits`"),
        ("edit", r#"{"fix":"o:1","edits":[]}"#, "`fix` and `edits` are two calls"),
        ("edit", r#"{"session":"a","undo":1}"#, "there is no session `a` here"),
        ("edit", r#"{"edits":[{"op":"remove","target":"mroe"}]}"#, "the nearest is `more`"),
        ("view", r#"{"name":"nothing"}"#, "`nothing` names nothing in this program"),
        ("view", r#"{"as":"diagram"}"#, "`as` is one of pseudo, class,"),
        ("view", r#"{"more":"o:12@8192"}"#, "there is no text `o:12` here"),
        ("diff", r#"{"old":"no/such/thing"}"#, "`no/such/thing` is no path, and as a commit: "),
        ("diff", r#"{"old":"m.slg","only":["nothing"]}"#, "nothing"),
        ("land", r#"{"base":"no-such-branch"}"#, "`no-such-branch` is no commit of the repository of "),
        ("story", r#"{"only":["nothing"]}"#, "`nothing` names nothing in this program"),
        ("edges", r#"{}"#, "`name` is missing"),
        ("edges", r#"{"name":"count"}"#, "`count` is a state: edges are of a fn or a rule"),
        ("fill", r#"{"hole":"price"}"#, "the program has no hole"),
        ("ask", r#"{"only":["nothing"]}"#, "`nothing` names nothing in this program"),
        ("laws", r#"{"only":["nothing"]}"#, "`nothing` names nothing in this program"),
        ("build", r#"{"out":"../elsewhere"}"#, "`out` is a directory below the project"),
        ("build", r#"{"out":"/tmp"}"#, "`out` is a directory below the project"),
        ("build", r#"{}"#, "the program has no app"),
    ];
    for (tool, arguments, why) in cases {
        let said = exchange(&dir, &[call(1, tool, arguments)]);
        let (shown, failed) = told(&said[0]);
        assert!(failed && shown.contains(why), "{tool} {arguments}: {shown}");
    }
    assert_eq!(std::fs::read_to_string(dir.join("m.slg")).unwrap(), COUNT);
}

/// An app without a note that keeps its states is printed, and the reply names the note.
#[test]
fn a_build_says_what_the_app_forgets() {
    let app = "use cli;\n@on(cli(\"more\"))\nrule go() = { more(); }\n@target(ts)\n@bin(\"count\")\n";
    let dir = project("forgets", &format!("{app}app Count(rules: [go]);\n{COUNT}"));
    let said = exchange(&dir, &[call(1, "build", "{}")]);
    let (shown, failed) = told(&said[0]);
    assert!(!failed && shown.contains("forgets: m.count\n"), "{shown}");
    assert!(shown.contains("keptBy: @store(file(\".count.json\"))"), "{shown}");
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
            call(2, "view", r#"{"name":"more","session":"a"}"#),
            call(3, "view", r#"{"name":"more"}"#),
            call(4, "view", r#"{"name":"more","session":"b"}"#),
            edit(5, "a", fix),
            call(6, "test", r#"{"session":"a"}"#),
            edit(7, "a", r#""undo":1"#),
            edit(8, "a", &format!(r#"{fix},"write":true"#)),
            call(9, "test", "{}"),
        ],
    );
    let told = |i: usize| told(&said[i - 1]).0;
    assert!(told(1).starts_with("not written; "), "{}", told(1));
    let has_two = |i: usize| told(i).contains("+ 2");
    assert_eq!((has_two(2), has_two(3), has_two(4)), (true, false, false));
    assert!(told(6).starts_with("1 passed\nsession a: 2 not on disk yet"), "{}", told(6));
    assert!(told(7).contains("session a: 1 not on disk yet"), "{}", told(7));
    assert!(told(8).starts_with("written; "), "{}", told(8));
    assert_eq!(told(9), "1 passed\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("m.slg")).unwrap(),
        COUNT.replace("+ 1", "+ 2").replace("== 1", "== 2")
    );
}

/// The pages of a long text are all of it, and one mistake made nine hundred times is said once.
#[test]
fn no_reply_is_longer_than_a_model_can_take_in() {
    const MOST: usize = 9 * 1024;
    let many: String = (0..900).map(|i| format!("fn f{i}(n: Int) -> Int = n + {i};\n\n")).collect();
    let dir = project("long", &many);
    // The server that kept it ends with the exchange, so each time all pages before are asked for again.
    let mut calls = vec![call(1, "view", r#"{"as":"pseudo"}"#)];
    let mut read = String::new();
    loop {
        let said = exchange(&dir, &calls);
        let (page, _) = told(said.last().unwrap());
        assert!(page.len() < MOST, "{} bytes", page.len());
        let Some((shown, more)) = page.rsplit_once('[').filter(|(_, more)| more.contains("bytes more: view ")) else {
            read += page;
            break;
        };
        read += shown;
        let arguments = more.split_once("view ").unwrap().1.trim_end_matches(']');
        calls.push(call(u32::try_from(calls.len()).unwrap() + 1, "view", arguments));
    }
    assert!(calls.len() > 2 && (0..900).all(|i| read.contains(&format!("f{i}("))), "{} pages", calls.len());

    let wrong: String = (0..900).map(|i| format!("fn f{i}(n: Int) -> Int = m + {i};\n\n")).collect();
    let said = exchange(&project("many", &wrong), &[call(1, "test", "{}")]);
    let (said, _) = told(&said[0]);
    assert!(said.starts_with("the program does not check, so nothing ran: 900 errors\n"), "{said}");
    assert!(said.len() < MOST && said.matches("E-NAME-UNKNOWN").count() == 1, "{} bytes: {said}", said.len());
}

/// While something is mended the first failure is enough, and nobody takes the others for green.
#[test]
fn a_test_that_ends_at_the_first_failure_says_how_many_were_not_run() {
    let source = "fn one() -> Int = 2;\ntest a = { assert one() == 1; }\ntest b = { assert one() == 1; }\n\
        test c = { assert one() == 2; }\n";
    let dir = project("fail-fast", source);
    let said = exchange(&dir, &[call(1, "test", r#"{"fail_fast":true}"#), call(2, "test", "{}")]);
    let (first, whole) = (told(&said[0]).0, told(&said[1]).0);
    assert!(first.starts_with("1 failed; 2 not run, for it ended at the first that failed\n"), "{first}");
    assert!(whole.starts_with("1 passed, 2 failed\n"), "{whole}");
}

/// A red check comes with the edit that mends it, in a session too, where the program is not on disk.
#[test]
fn what_mends_a_check_and_some_checks_alone() {
    let source = "fn price(n: Int) -> Int = n * 9;\ntest ten = { assert price(10) == 90; }\ntest none = { assert price(0) == 0; }\n";
    let dir = project("mends", source);
    let wrong =
        r#"{"session":"a","edits":[{"op":"replace","target":"m.price","with":"fn price(n: Int) -> Int = n * 8;"}]}"#;
    let lines = [
        call(1, "edit", wrong),
        call(2, "test", r#"{"session":"a"}"#),
        call(3, "test", r#"{"session":"a","only":["m.none"]}"#),
        call(4, "test", r#"{"only":["m.nothing"]}"#),
        call(5, "test", "{}"),
    ];
    let said = exchange(&dir, &lines);
    let fix = fix_of(told(&said[0]).0, "`9` for `8` in m.price");
    assert_eq!(fix, fix_of(told(&said[1]).0, "`9` for `8` in m.price"));
    assert!(told(&said[2]).0.starts_with("1 passed\n"), "{}", told(&said[2]).0);
    assert!(told(&said[3]).1, "{}", told(&said[3]).0);
    assert_eq!(told(&said[4]).0, "2 passed\n", "nothing was written");
    // The same call mends the program of the session, and there alone.
    let in_session = format!("{{\"session\":\"a\",{}", &fix[1..]);
    let said =
        exchange(&dir, &[&lines[..2], &[call(6, "edit", &in_session), call(7, "test", r#"{"session":"a"}"#)]].concat());
    assert!(!told(&said[2]).1, "{}", told(&said[2]).0);
    assert!(told(&said[3]).0.starts_with("2 passed\n"), "{}", told(&said[3]).0);
}
