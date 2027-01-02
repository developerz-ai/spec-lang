//! How `spec-lang land` says what it found: in words that are true, and once.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/landing.rs"]
mod landing;

use landing::{Repo, changed};

fn told(name: &str, before: &str, changes: &[(&str, &str)]) -> (Option<i32>, String) {
    let repo = Repo::quick(&format!("told-{name}"), before);
    repo.write_hall(&changed(before, changes));
    let (code, text, _) = repo.land(&["HEAD"]);
    (code, text)
}

/// A guard that goes from a rule to its only caller refuses nobody whom nobody refused before.
#[test]
fn a_guard_that_was_asked_already_refuses_no_more() {
    let desk = "\
state n: Int = 0;
@uses(n.write)
@guard(k <= 10 else TooMuch)
rule put(k: Int) = { n = n + k; }
@why(\"adds\")
@uses(n.write)
@fails(TooMuch)
pub rule add(k: Int) = { put(k); }
test one = { add(3); add(11) -> fail TooMuch; }
";
    let (code, text) = told("moved", desk, &[("@fails(TooMuch)", "@guard(k <= 10 else TooMuch)")]);
    assert_eq!(code, Some(0), "{text}");
    let same = "written otherwise, and no difference found\n  hall.add  rule  ./hall.slg:5:1\n    `@guard(k <= 10 else TooMuch)` is new, and refused nobody in ";
    assert!(text.contains(same) && text.contains(" runs who got in before\n"), "{text}");
    assert!(!text.contains("refuses more"), "{text}");
}

/// Of whole numbers one that is at least six is more than five, and of others it is not.
#[test]
fn a_whole_number_is_compared_in_two_ways() {
    let program = |of: &str, says: &str| {
        format!(
            "const LEAST: Int = 6;\nstate n: Int = 0;\n@why(\"least\")\npub fn least() -> Int = LEAST;\n\
             @why(\"adds\")\n@uses(n.write)\n@guard({says} else No)\npub rule add(k: {of}, name: Text) = {{ n = n + 1; }}\n\
             test one = {{ assert least() == 6; assert n == 0; }}\n"
        )
    };
    let (same, less, more) = ("written otherwise, and no difference found", "weaker, and no", "refuses more");
    for (i, (of, was, is, says)) in [
        ("Int", "k >= 6", "k > 5", same),
        ("Int", "k >= 6", "k > 4", less),
        ("Int", "k >= 6", "k >= 5", less),
        ("Int", "k >= 6", "k > 6", more),
        ("Int", "k <= 5", "k < 6", same),
        ("Int", "k <= 5", "k < 7", less),
        ("Int", "6 <= k", "5 < k", same),
        ("Int", "6 <= k", "k > 5", same),
        ("Int", "6 <= k", "4 < k", less),
        ("Int", "not (k < 6)", "not (k <= 5)", same),
        ("Int", "not (k < 6)", "not (k < 5)", less),
        ("Int", "not (k < 6)", "not (k <= 6)", more),
        ("Int", "k >= 6 or name == \"a\"", "k > 5 or name == \"a\"", same),
        ("Int", "k >= 6 or name == \"a\"", "k > 4 or name == \"a\"", less),
        ("Int", "k >= -3", "k > -4", same),
        ("Int", "k >= -3", "k > -5", less),
        ("0..=99", "k >= 6", "k > 5", same),
        ("u8", "k >= 6u8", "k > 5u8", same),
        ("Text", "k.size >= 6", "k.size > 5", same),
        ("Decimal[1]", "k >= 6", "k > 5", less),
        ("Time", "k >= 6s", "k > 5s", less),
        ("Int", "k >= LEAST", "k > 5", less),
    ]
    .into_iter()
    .enumerate()
    {
        let repo = Repo::quick(&format!("told-whole-{i}"), &program(of, was));
        repo.write_hall(&program(of, is));
        let (code, text, _) = repo.land(&["HEAD"]);
        let is_so = code == Some(if says == less { 3 } else { 0 });
        assert!(is_so && text.contains(&format!("\n{says}")), "{of}: {was}, {is}: {code:?} {text}");
    }
    // A caller owes as much, and a law and a test ask as much.
    let desk = "\
@pre(k >= 6)
@why(\"grows\")
pub fn grow(k: Int) -> Int = k + 1;
law grown(k: 6..=99) = grow(k) >= 7;
law each(all: List[6..=9]) = all.all(k => grow(k) >= 7);
test one = { assert grow(6) >= 7; }
";
    for (i, (was, is, code)) in [
        ("@pre(k >= 6)", "@pre(k > 5)", 0),
        ("@pre(k >= 6)", "@pre(k > 4)", 3),
        ("= grow(k) >= 7", "= grow(k) > 6", 0),
        ("= grow(k) >= 7", "= grow(k) > 5", 3),
        ("=> grow(k) >= 7", "=> grow(k) > 6", 0),
        ("=> grow(k) >= 7", "=> grow(k) > 5", 3),
        ("grow(6) >= 7", "grow(6) > 6", 0),
        ("grow(6) >= 7", "grow(6) > 5", 3),
    ]
    .into_iter()
    .enumerate()
    {
        let (is_so, text) = told(&format!("asked-{i}"), desk, &[(was, is)]);
        assert_eq!(is_so, Some(code), "{was}, {is}: {text}");
    }
}

/// What hangs on it, and not itself; the value that is new, and not only those that an example had; the claim that went
/// with a parameter; a size of at least one, which is more than none.
#[test]
fn the_words_are_about_what_changed() {
    let desk = "\
type Role = Admin | Guest;
state n: Int = 0;
fn role(who: Text, code: Text) -> Role = if who == \"root\" and code == \"4711\" then Admin else Guest;
@why(\"opens\")
@fails(No)
@uses(n.write)
pub rule open(who: Text, code: Text) = { if role(who, code: code) != Admin { fail No; } n = n + 1; }
@why(\"money back\")
@uses(n.write)
@retry(5)
pub task refund(sum: 1..=99, reason: Text where self.trim().size >= 3 = \"none\") = { pay(sum); }
@uses(n.write)
rule pay(sum: 1..=99) = { n = sum; }
@why(\"names\")
@uses(n.write)
@guard(who.size >= 1 else NoName)
pub rule name(who: Text) = { n = who.size; }
test may = { open(\"root\", code: \"4711\"); }
";
    let door = "code == \"4711\" or who == \"zz\" and code == \"99\" then";
    for (what, was, is, code, says) in [
        ("door", "code == \"4711\" then", door, 3, "it names `\"99\"` and `\"zz\"`, which it did not"),
        ("retry", "@retry(5)", "@retry(2)", 3, "it is `pub`: others may hang on it"),
        (
            "reason",
            ", reason: Text where self.trim().size >= 3 = \"none\"",
            "",
            0,
            "parameter `reason` is gone, which was Text where",
        ),
        ("size", "who.size >= 1", "who.size > 0", 0, "nothing was found weaker, and 1 is written otherwise"),
    ] {
        let (is_so, text) = told(what, desk, &[(was, is)]);
        assert!(is_so == Some(code) && text.contains(says), "{what}: {is_so:?} {text}");
    }
}

/// A field that is shorter now refuses more wherever it stands, and an `error` is one with its code and its status.
#[test]
fn what_says_the_same_is_told_once() {
    let desk = "\
use errors;
error Short(left: Int) = \"{left} are left\";
type Note(text: Text[0..=20]);
state notes: Map[Int, Note];
fn longest(all: List[Note]) -> Int = all.map(it.text.size).max() else 0;
fn is_there(note: Note) -> Bool = note.text.size > 0;
@why(\"writes\")
@uses(notes.write)
pub rule write(no: Int, note: Note) = { notes[no] = note; }
test one = { write(1, note: Note(\"a\")); assert longest(notes.values) == 1; assert is_there(notes[1]); }
";
    let (code, text) = told("shorter", desk, &[("0..=20", "0..=10")]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(text.matches("it leans on hall.Note").count(), 1, "{text}");
    assert!(text.contains(" more like it: `hall."), "{text}");
    let (code, text) = told("sentence", desk, &[("are left\"", "are left over\"")]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("nor are `hall.Short.") && text.contains(", which it stands for\n"), "{text}");
    assert!(text.ends_with("and 1 is written otherwise: look at it\n"), "{text}");
}

/// An arrow or an `else` in a text or inside a condition is a part of it, and no end.
#[test]
fn a_text_that_looks_like_a_clause_is_none() {
    let way = "@cases(1 -> \"a -> b\", 2 -> \"b\")\nfn way(n: Int) -> Text = if n == 1 then \"a -> b\" else \"b\";\n";
    let (code, text) = told("row", way, &[("\"a -> b\"", "\"c\"")]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("the row `1 -> \"a -> b\"` is `1 -> \"c\"` now"), "{text}");
    let rule = |note: &str| format!("state most: Map[Text, Int];\n{note}\nrule add(a: Text, n: Int) = {{}}\n");
    for (i, (was, is)) in [
        ("@guard(a != \"one else old\" else Bad)", "@access(a != \"one else new\" else Bad)"),
        ("@guard(n <= (most.get(a) else 50) else Bad)", "@access(n <= (most.get(a) else 90) else Bad)"),
    ]
    .into_iter()
    .enumerate()
    {
        let (code, text) = told(&format!("else-{i}"), &rule(was), &[(was, is)]);
        assert_eq!(code, Some(3), "{text}");
        assert!(text.contains(&format!("`{was}` is gone")), "{text}");
        // The same condition is asked by the other of the two notes.
        let moved = was.replace("@guard", "@access");
        let (code, text) = told(&format!("moved-{i}"), &rule(was), &[(was, &moved)]);
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains(&format!("`{was}` is `{moved}` now")), "{text}");
    }
}

/// A number between two others is held against both: `4 < y` lets a `y` of 5 by, and `5 < y` does not.
#[test]
fn a_number_between_two_is_a_limit_of_each() {
    let pairs = "\
fn far(x: Int, y: Int) -> Bool = x < 3 and y > 7;
law pairs(x: 0..=9, y: 0..=9) = far(x, y) implies x < 5 < y;
law ends(x: 0..=9) = far(x, 9) implies 0 <= x < 5;
";
    for (name, was, is, code) in [
        ("between", "x < 5 < y", "x <= 4 < y", 3),
        ("between-up", "x < 5 < y", "x < 5 <= y", 3),
        ("ends", "0 <= x < 5", "0 <= x <= 4", 0),
    ] {
        let (is_so, text) = told(name, pairs, &[(was, is)]);
        assert_eq!(is_so, Some(code), "{name}: {text}");
    }
}
