//! `spec-lang explain`: every code has a program that gets it, every word one that uses it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::words;
use spec_lang_verbs::explain::explain;
use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("explain").args(args).output().unwrap();
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    (out.status.code().unwrap(), text(out.stdout), text(out.stderr))
}

fn why(topic: &str) -> String {
    explain(Some(topic)).unwrap_err()
}

/// The wrong program is a case of `src/golden/`, and the answer below it what the toolchain says of it now.
#[test]
fn every_code_has_a_wrong_program_and_what_is_said_of_it() {
    let codes = explain(Some("codes")).unwrap().says;
    let codes: Vec<&str> = codes.lines().filter_map(|l| l.split_whitespace().next()).collect();
    assert!(codes.len() > 45, "{codes:?}");
    for code in codes {
        let page = explain(Some(code)).unwrap();
        if ["E-PROVE-AUDIT", "E-PROVE-UNSOUND"].contains(&code) {
            assert!(page.programs.is_empty() && page.more[0].starts_with("no program is known"), "{code}: {page:?}");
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
        let page = explain(Some(word)).unwrap();
        assert_eq!(page.programs.len(), 1, "{word}");
    }
    let law = explain(Some("law")).unwrap();
    assert_eq!(law.more, ["in the lessons 8, 9, 10: `spec-lang explain 8`"]);
}

#[test]
fn what_the_toolchain_does_not_have_is_said_to_be_missing() {
    for word in ["@memo", "@place", "kind"] {
        let page = explain(Some(word)).unwrap();
        assert!(page.says.ends_with("this toolchain does not have it yet"), "{word}: {}", page.says);
        assert!(page.programs[0].answer.as_ref().unwrap().contains("E-UNSUPPORTED"), "{word}");
    }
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
