//! A member that does not exist, answered with those that do what the program asks for.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_testing::Config;
use spec_lang_verbs::{Overlay, Project};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The one mistake of a program.
fn mistake(text: &str) -> Diag {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let name = format!("members-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let project = Project::open(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let config = Config { jobs: 1, ..Config::default() };
    let stopped = project.check_and_advise(&Overlay::new(), config, &Store::Off).expect_err(text);
    let [one] = stopped.errors() else { panic!("{text}: {:?}", stopped.errors()) };
    one.clone()
}

/// The texts of its edits, those of each option, and the last thing it says.
fn offered(text: &str) -> (Vec<String>, Vec<String>, String) {
    let d = mistake(text);
    let texts = |edits: &[spec_lang_diag::Edit]| edits.iter().map(|e| e.text.clone()).collect::<Vec<_>>();
    let options = d.alternatives.iter().flat_map(|a| texts(&a.edits)).collect();
    (texts(&d.edits), options, d.notes.last().cloned().unwrap_or_default())
}

#[test]
fn a_case_tells_apart_what_the_types_do_not() {
    let clean = |case: &str| offered(&format!("@cases({case})\nfn f(t: Text) -> Text = t.strip();"));
    assert_eq!(clean("\"  A b \" -> \"A b\"").0, ["trim"]);
    assert_eq!(clean("\"  A b \" -> \"  a b \"").0, ["lower"]);
    let (edits, options, says) = clean("\"ab\" -> \"ab\"");
    assert_eq!((edits.len(), options), (0, vec!["lower".to_string(), "trim".to_string()]));
    assert_eq!(says, "with each of `lower`, `trim` the case or test that reaches this passes");
}

#[test]
fn a_test_that_calls_it_counts_too() {
    let text = "state xs: List[Int] = [];
rule add(n: Int) = { xs.append(n); }
test added = { add(3); add(4); xs -> [3, 4]; }";
    let (edits, options, says) = offered(text);
    assert_eq!((edits, options.len()), (vec!["push".to_string()], 0));
    assert_eq!(says, "with `push` the case or test that reaches this passes");
}

/// What is spelt almost so is no answer when it does not fit.
#[test]
fn what_nothing_fits_gets_no_edit() {
    let (edits, options, says) = offered("fn f(xs: List[Int]) -> Text = xs.some(x => x > 0);");
    assert_eq!((edits.len(), options.len()), (0, 0));
    assert_eq!(says, "no member of it fits here with these arguments");
    let counted = "@cases([1, -2, 3] -> 2)\nfn f(xs: List[Int]) -> Int = xs.tally(x => x > 0);";
    let (edits, options, says) = offered(counted);
    assert_eq!((edits.len(), options.len()), (0, 0));
    assert!(says.ends_with("and with each the case or test that reaches this fails"), "{says}");
}

#[test]
fn without_a_case_a_known_name_stands_and_others_are_listed() {
    let (edits, options, says) = offered("fn f(xs: List[Int]) -> Int = xs.length();");
    assert_eq!((edits, options.len()), (vec!["size".to_string()], 0));
    assert!(says.contains("`first`") && says.ends_with("too; no case or test says which"), "{says}");
    let (edits, _, _) = offered("fn f(xs: List[Int]) -> Bool = xs.some(x => x > 0);");
    assert_eq!(edits, ["any"]);
    // What the types alone allow is said, not offered.
    let (edits, options, says) = offered("fn f(xs: List[Int]) -> Bool = xs.holds(x => x > 0);");
    assert_eq!((edits.len(), options.len()), (0, 0));
    assert_eq!(says, "the types let `all`, `any` stand here; no case or test says which");
}

#[test]
fn the_parentheses_come_and_go_with_the_member() {
    let counted = "@cases([5, 7, 9] -> 3)\nfn f(xs: List[Int]) -> Int = xs.length();";
    let d = mistake(counted);
    let at = d.edits[0].span;
    assert_eq!(&counted[at.lo as usize..at.hi as usize], "length()");
    assert_eq!(d.edits[0].text, "size");
    assert_eq!(offered("@cases(\" a \" -> \"a\")\nfn f(t: Text) -> Text = t.strip;").0, ["trim()"]);
}

/// Another mistake hides whether a member is right: then the spelling alone counts, as in `Project::check`.
#[test]
fn a_second_mistake_leaves_the_spelling() {
    let text = "fn f(xs: List[Int]) -> Int = xs.length().foo;";
    let (edits, _, says) = offered(text);
    assert_eq!((edits, says.as_str()), (vec!["size".to_string()], "did you mean `size`?"));
    let at = mistake(text).edits[0].span;
    assert_eq!(&text[at.lo as usize..at.hi as usize], "length()", "it is read without parentheses");
}

/// A member with which a run has no end is one that fails.
#[test]
fn a_loop_without_end_ends() {
    let text = "@cases([3] -> 0)
fn f(xs: List[Int]) -> Int = {
  var n = xs.first;
  while n > xs.least() { n = n + 1; }
  return 0;
}";
    let (edits, options, _) = offered(text);
    assert!(edits.is_empty() || !options.contains(&"size".to_string()), "{edits:?} {options:?}");
}
