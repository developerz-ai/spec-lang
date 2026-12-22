//! The lock file: what it says, how it merges, and what it refuses.

#![allow(clippy::unwrap_used)]

use spec_lang_ledger::Lock;

fn lock(moves: &[(&str, &str)]) -> Lock {
    Lock { moves: moves.iter().map(|(name, id)| (name.to_string(), id.to_string())).collect() }
}

#[test]
fn an_entry_has_a_line_of_its_own_in_the_order_of_the_names() {
    let text = "{\n  \"format\": 1,\n  \"moves\": {\n    \"m.b\": \"m.x\",\n    \"m.c\": \"m.a\"\n  }\n}\n";
    assert_eq!(lock(&[("m.c", "m.a"), ("m.b", "m.x")]).to_string(), text);
    assert_eq!(lock(&[]).to_string(), "{\n  \"format\": 1,\n  \"moves\": {}\n}\n");
}

#[test]
fn what_is_written_is_read_back() {
    for moves in [&[][..], &[("m.b", "m.x")], &[("m.b", "m.x"), ("m.c", "m.a~2"), ("q\":\"", "é\n")]] {
        assert_eq!(Lock::read(&lock(moves).to_string()), Ok(lock(moves)));
    }
}

/// Two branches add an entry each, apart from one another: the lines of both are the file.
#[test]
fn two_additions_merge_by_line() {
    let base = [("m.d", "m.1"), ("m.m", "m.2"), ("m.t", "m.3")];
    let with = |more: &[(&str, &str)]| lock(&[&base[..], more].concat()).to_string();
    let (ours, theirs) = (with(&[("m.a", "m.4")]), with(&[("m.p", "m.5")]));
    let ours: Vec<&str> = ours.lines().collect();
    let added = |line: &&str| !ours.contains(line);
    let mut merged = ours.clone();
    let at = theirs.lines().position(|l| added(&l)).unwrap();
    // One line further down than on their side, for the one that is ours.
    merged.insert(at + 1, theirs.lines().find(added).unwrap());
    assert_eq!(Lock::read(&merged.join("\n")), Ok(lock(&[&base[..], &[("m.a", "m.4"), ("m.p", "m.5")]].concat())));
}

#[test]
fn what_a_merge_or_a_hand_got_wrong_is_refused() {
    let refused = [
        ("", "line 1, column 1"),
        ("[]", "not an object"),
        ("{\"moves\": {}}", "no `format`"),
        ("{\"format\": 2}", "format 2: this toolchain reads format 1"),
        ("{\"format\": 1, \"claims\": {}}", "a section `claims`, which this toolchain does not know"),
        ("{\"format\": 1, \"moves\": []}", "`moves` is not an object"),
        ("{\"format\": 1, \"moves\": {\"m.a\": 1}}", "`moves`: `m.a` is not moved from a name"),
        ("{\"format\": 1, \"moves\": {\"m.a\": \"m.x\", \"m.a\": \"m.y\"}}", "the key \"m.a\" a second time"),
        (
            "{\"format\": 1, \"moves\": {\"m.a\": \"m.x\", \"m.b\": \"m.x\"}}",
            "`m.b` and another declaration both come from `m.x`",
        ),
    ];
    for (text, why) in refused {
        let error = Lock::read(text).unwrap_err();
        assert!(error.contains(why), "{text}: {error}");
    }
}
