//! `spec-lang explain`: every code has a program that gets it, every word one that uses it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/files.rs"]
mod files;

use spec_lang_diag::{all_elsewhere, words};
use spec_lang_syntax::{FileId, parse_all};
use spec_lang_verbs::explain::{Page, explain};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What is said here, where the libraries of the repository are found.
fn page(topic: &str) -> Page {
    explain(Some(topic), Path::new(".")).unwrap_or_else(|why| panic!("{topic}: {why}"))
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("explain").args(args).output().unwrap();
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    (out.status.code().unwrap(), text(out.stdout), text(out.stderr))
}

fn why(topic: &str) -> String {
    explain(Some(topic), Path::new(".")).unwrap_err()
}

/// The wrong program is a case of `src/golden/`, and the answer below it what the toolchain says of it now.
#[test]
fn every_code_has_a_wrong_program_and_what_is_said_of_it() {
    let codes = page("codes").says;
    let codes: Vec<&str> = codes.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert!(codes.len() > 45, "{codes:?}");
    for code in codes {
        let page = page(code);
        let without = match code {
            "E-PROVE-AUDIT" | "E-PROVE-UNSOUND" => Some("no program is known"),
            "E-UNSUPPORTED" => Some("no form of the language gets it"),
            _ => None,
        };
        if let Some(says) = without {
            assert!(page.programs.is_empty() && page.more[0].starts_with(says), "{code}: {page:?}");
            continue;
        }
        let wrong = &page.programs[0];
        assert_eq!(wrong.title, "wrong", "{code}");
        assert!(!wrong.source.contains("//~"), "{code}: {}", wrong.source);
        let of_an_edit = ["E-EDIT", "E-STALE"].contains(&code);
        assert_eq!(wrong.answer.is_none(), of_an_edit, "{code}");
        assert!(wrong.answer.iter().all(|a| a.contains(&format!("[{code}]"))), "{code}: {:?}", wrong.answer);
    }
}

#[test]
fn every_word_has_a_page() {
    for word in words() {
        let page = page(word);
        // What a value has stands below the program.
        let members = page.programs.iter().skip(1).filter(|shown| shown.title == "what a value of it has").count();
        assert_eq!(page.programs.len(), 1 + members, "{word}: {:?}", page.programs);
    }
    assert!(page("Text").programs[1].source.contains("fn trim() -> Text;"), "{:?}", page("Text"));
    let law = page("law");
    assert_eq!(law.more[0], "in the lessons 8, 9, 10: `spec-lang explain 8`");
}

/// Whoever comes from another language asks for its word, and gets a program with ours.
#[test]
fn a_word_of_another_language_has_the_page_of_ours() {
    for row in all_elsewhere() {
        for name in row.names.iter().filter(|name| !words().any(|word| word == **name)) {
            let page = page(name);
            // A library may have it for something else, and says so first.
            let said = [std::slice::from_ref(&page.says), &page.more[..]].concat().join("\n");
            assert!(
                said.contains(&format!("here `{}`: {}", row.topic, row.says))
                    || said.contains(&format!("`{}` here: {}", row.topic, row.says)),
                "{name}: {said}"
            );
        }
    }
    // As somebody would type it.
    for (asked, ours) in [("state machine", "flow"), ("toLowerCase", "lower"), ("for loop", "for"), ("null", "none")] {
        let page = page(asked);
        assert!(page.topic == ours || page.says.contains(&format!("here `{ours}`")), "{asked}: {}", page.says);
    }
}

#[test]
fn what_is_kept_for_a_later_version_is_said_to_be_so() {
    let page = page("@place");
    assert!(page.says.ends_with("is not part of 1.0: the name is kept for a later version"), "{}", page.says);
    assert!(page.programs[0].answer.as_ref().unwrap().contains("E-RESERVED"));
}

#[test]
fn a_topic_is_a_code_a_program_of_one_a_word_or_a_number() {
    let (code, page, _) = run(&["e-name-private"]);
    assert_eq!(code, 0);
    assert!(page.starts_with("E-NAME-PRIVATE: a name of another module that is not `pub`"), "{page}");
    assert!(page.contains("\nwrong:\n") && page.contains("error[E-NAME-PRIVATE]: `secret` is not `pub` in tools"));
    assert!(run(&["E-NAME-UNKNOWN/misspelt"]).1.contains("did you mean `total`?"));
    assert!(run(&["1"]).1.contains("spec-lang explain 1 --write"));
    let (code, contents, _) = run(&[]);
    assert_eq!(code, 0);
    assert!(contents.contains("  10  The software") && contents.contains("@guard"), "{contents}");
    assert_eq!(run(&["language"]).1.matches(".slg:\n").count(), 10);
}

#[test]
fn a_topic_that_is_none_gets_the_nearest() {
    assert!(why("e-name-privat").ends_with("did you mean `E-NAME-PRIVATE`?"));
    assert!(why("@gaurd").ends_with("did you mean `@guard`?"));
    assert!(why("E-OPEN/divison").contains("one of division"));
    assert!(why("frobnicate").ends_with("`explain` alone says what there is"));
    let (code, out, err) = run(&["frobnicate"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("error: nothing is called `frobnicate`"));
}

fn empty(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("explain-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The words that the page of a library lists, a note with its `@`.
fn words_of(library: &str) -> Vec<String> {
    let says = page(library).says;
    let lines = says.lines().filter(|l| l.starts_with("  ") && !l.starts_with("  offers "));
    let words = |l: &str| -> Vec<String> {
        let mut parts = l.split_whitespace();
        match (parts.next(), parts.next()) {
            // The members of a type in one line: `of List size first ..`.
            (Some("of"), Some(ty)) => parts.map(|member| format!("{ty}.{member}")).collect(),
            (_, name) => vec![name.unwrap().to_string()],
        }
    };
    lines.flat_map(words).collect()
}

/// No list says which words there are, so a library written tomorrow has to pass this too.
#[test]
fn every_word_of_every_library_has_its_form_its_use_and_a_program_that_checks() {
    let files = files::walk(&files::repo("libs"), "slg").into_iter();
    let declares = |f: &PathBuf| f.ends_with("vocab.slg") || f.ends_with("contract.slg");
    let libraries: BTreeSet<PathBuf> = files.filter(declares).map(|f| f.parent().unwrap().to_path_buf()).collect();
    assert!(libraries.len() > 8, "{libraries:?}");
    let mut examples = BTreeSet::new();
    let mut without = Vec::new();
    for library in libraries.iter().map(|dir| dir.file_name().unwrap().to_str().unwrap().to_string()) {
        let words = words_of(&library);
        assert!(!words.is_empty(), "{library}");
        for word in words {
            let (sign, name) = word.strip_prefix('@').map_or(("", &word[..]), |name| ("@", name));
            let of = if name.starts_with(&format!("{library}.")) { String::new() } else { format!("{library}.") };
            let full = format!("{sign}{of}{name}");
            let page = page(&full);
            assert_eq!(page.programs[0].title, "its form", "{full}");
            let (_, errors) = parse_all(FileId(0), &page.programs[0].source);
            assert!(errors.is_empty(), "{full}: {}", page.programs[0].source);
            let brings = if library == "core" { "every program has it".into() } else { format!("`use {library};`") };
            // It is there by its `use`, or the page says that it is not there yet and shows how it is refused.
            let is_there = page.more.iter().any(|m| m.starts_with(&brings));
            let is_missing = page.more.iter().any(|m| m == "of the language, and this toolchain does not have it yet");
            let is_refused = page.programs.iter().any(|p| p.answer.is_some());
            assert!(is_there != is_missing && is_missing == is_refused, "{full}: {page:?}");
            match page.programs.get(1) {
                Some(shown) => {
                    examples.insert((shown.title.clone(), shown.source.clone(), shown.answer.is_some()));
                }
                None => without.push(full),
            }
        }
    }
    for (title, example, is_refused) in examples {
        // A part of a long program does not run alone. It stands word for word in a file of the repository, and that one
        // is run: with its library's suite, the corpus or the lessons.
        if let Some(from) = title.strip_prefix("for example, a part of ") {
            let runs = ["libs/", "src/libs/", "src/corpus/", "docs/learn/"].iter().any(|dir| from.starts_with(dir));
            let whole = std::fs::read_to_string(files::repo(from)).unwrap_or_default();
            assert!(runs && whole.contains(&example), "{title}: {example}");
            assert!(parse_all(FileId(0), &example).1.is_empty() && example.lines().count() < 60, "{title}: {example}");
            continue;
        }
        // A program may say its own name, so it keeps it: `src/corpus/vocab-errors/seats.slg`.
        let dir = empty("example");
        let file = title.rsplit('/').next().filter(|name| name.ends_with(".slg")).unwrap_or("example.slg");
        std::fs::write(dir.join(file), &example).unwrap();
        let test =
            Command::new(env!("CARGO_BIN_EXE_spec-lang")).args(["test", ".", "--no-cache"]).current_dir(&dir).output();
        let out = test.unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        // What a page shows as refused is refused today, and whatever else it shows is green.
        assert_eq!(out.status.success(), !is_refused, "{title}: {example}{said}");
        let codes = ["E-UNSUPPORTED", "E-RESERVED"];
        assert!(!is_refused || codes.iter().any(|code| said.contains(code)), "{title}: {example}{said}");
    }
    println!("no program uses: {}", without.join(" "));
}

#[test]
fn a_word_of_a_library_comes_with_what_a_use_of_it_stands_for() {
    let (code, error, _) = run(&["error"]);
    assert_eq!(code, 0);
    assert!(error.starts_with("error: a failure with a cause, one status and a stable code\n"), "{error}");
    for part in
        ["pub type this(data);", "pub const status: Int;", "pub fn cause(data) -> Text;", "`use errors;` brings it"]
    {
        assert!(error.contains(part), "{part}: {error}");
    }
    let line = page("cli.out.line");
    assert_eq!(line.programs[0].source, "@uses(out.write)\nrule line(text: Text);");
    assert_eq!(page("game.out.line").programs, line.programs);
    assert!(line.more.contains(&"`use cli;` brings it, and so does `use game;`".to_string()), "{:?}", line.more);
    assert!(page("slice").programs[0].source.contains("fn slice(t: Text, at: Count, size: Count) -> Text;"));
}

#[test]
fn where_a_name_is_a_note_too_the_sign_says_which_is_meant() {
    let (kind, note) = (page("page"), page("@page"));
    assert!(kind.says.starts_with("what somebody sees") && note.says.starts_with("a long answer in pieces"));
    assert!(kind.more.contains(&"`@page` is a note of web: `spec-lang explain @page`".to_string()), "{:?}", kind.more);
    assert_eq!(page("@web.page").programs, note.programs);
    // Where it is only one of them, both ways of writing it are heard.
    assert_eq!(page("index").programs, page("@index").programs);
}

#[test]
fn a_type_is_there_if_the_toolchain_says_so() {
    let (_, bytes, _) = run(&["Bytes.size"]);
    assert!(bytes.contains("every program has it"), "{bytes}");
    let (_, range, _) = run(&["Range"]);
    assert!(range.contains("a program does not write the name") && range.contains("fn map[U]"), "{range}");
    // While `Atomic` is refused its page shows that, and so does the page of a member of it.
    let refused = page("Atomic").programs.iter().any(|p| p.answer.is_some());
    assert_eq!(page("Atomic.load").programs.iter().any(|p| p.answer.is_some()), refused);
}

#[test]
fn a_member_that_several_types_have_shows_the_form_of_each() {
    let filter = page("filter");
    assert_eq!(filter.programs[0].title, "its forms");
    let forms = &filter.programs[0].source;
    assert!(forms.contains("// List, Array\nfn filter(p: T -> Bool) -> List[T];"), "{forms}");
    // One example is enough for them all, and a form that is the same of several is said once.
    let min = page("min");
    assert_eq!(min.programs.len(), 2, "{min:?}");
    assert_eq!(min.programs[0].source.matches("fn min(b: Self) -> Self;").count(), 1, "{}", min.programs[0].source);
    for word in ["min", "div", "remove", "entries", "at", "get"] {
        let lines = run(&[word]).1.lines().count();
        assert!(lines < 110, "{word}: {lines} lines");
    }
}

#[test]
fn a_type_says_what_a_value_of_it_has_also_where_another_has_the_same() {
    for (ty, has) in
        [("Money", "fn split(n: Int)"), ("Decimal", "fn split(n: Int)"), ("u8", "fn "), ("core.Money", "EUR")]
    {
        assert!(run(&[ty]).1.contains(has), "{ty}");
    }
    assert!(page("u8").says.contains("every program has it"), "{}", page("u8").says);
    assert_eq!(page("EUR").programs, page("Money").programs[..1]);
}

/// One name in another case is that name; where it is none, the nearest is asked for.
#[test]
fn the_case_of_a_word_is_no_riddle() {
    assert_eq!(page("Record").says, page("record").says);
    assert_eq!(page("LAW").programs, page("law").programs);
}

#[test]
fn a_page_says_what_its_program_cannot_show() {
    let law = page("law");
    assert!(law.programs[0].source.contains("@given(two)\nlaw two_stay"), "{law:?}");
    for (word, says) in [
        ("Trace", "time passes in a trace where"),
        ("after", "`@edge(Open -> Late, after: 30min)`"),
        ("at", "`s.at` is its time"),
        ("reply", "a library has another `reply`"),
        ("sum", "nothing lists the values of a sum"),
        ("now", "a test begins at `0s`"),
    ] {
        assert!(page(word).more.iter().any(|m| m.contains(says)), "{word}: {:?}", page(word).more);
    }
}

#[test]
fn a_word_that_two_libraries_have_names_both() {
    let bin = page("@bin");
    assert_eq!(bin.says, "in cli: the executable's name\nin game: the executable's name");
    assert!(
        ["in cli: `use cli;` brings it, and so does `use http;`", "in game: `use game;` brings it"]
            .iter()
            .all(|line| bin.more.iter().any(|m| m == line))
    );
    assert!(why("eror").ends_with("did you mean `error`?"));
}

/// Nothing is known of this library but its files.
#[test]
fn a_library_that_a_user_writes_is_explained_too() {
    let dir = empty("own-library");
    std::fs::create_dir_all(dir.join("libs/tea/tests")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let vocab = "// tea: how a pot is asked for.\n\n@why(\"minutes in the pot\")\npub type Steep = 1..=10;\n";
    std::fs::write(dir.join("libs/tea/vocab.slg"), vocab).unwrap();
    let suite = "use tea;\n\n@cases(3 -> 4)\nfn longer(n: Steep) -> Int = n + 1;\n";
    std::fs::write(dir.join("libs/tea/tests/pot.slg"), suite).unwrap();
    for from in [&dir, &dir.join("src")] {
        let steep = explain(Some("Steep"), from).unwrap();
        assert_eq!(steep.says, "minutes in the pot");
        assert_eq!(steep.programs[0].source, "pub type Steep = 1..=10;");
        assert_eq!(steep.programs[1].title, "for example, libs/tea/tests/pot.slg");
        assert_eq!(steep.more, ["`use tea;` brings it"]);
        assert!(explain(None, from).unwrap().says.contains(" tea"));
    }
}
