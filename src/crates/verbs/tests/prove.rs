//! The evidence of a program: what a line of the ledger is about is in its hash.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_verbs::prove::{Kept, Options, compare, keep, prove};
use spec_lang_verbs::{Overlay, Project};
use std::collections::BTreeMap;
use std::path::Path;

/// The hash of each line of the ledger.
fn hashes(name: &str, text: &str) -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("prove-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let loaded = Project::open(&dir).and_then(|p| p.check(&Overlay::new()));
    let loaded = loaded.unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
    let ledger = prove(&loaded, &[], Options::default()).unwrap().ledger.unwrap();
    ledger.rows.into_iter().map(|(claim, row)| (claim, row.hash)).collect()
}

/// An instance has no text of its own: its line hangs on the generic declaration and on the types it is made for.
#[test]
fn a_line_about_an_instance_changes_with_what_it_is_made_of() {
    let of = |size: u32, most: u32| {
        format!(
            "type Few[T] = List[T] where self.size <= {size};\n\
             type Item(price: 0..={most});\n\
             fn one[T](x: T) -> Few[T] = [x];\n\
             pub fn item(p: Item) -> Few[Item] = one(p);\n\
             pub fn number(n: Int) -> Few[Int] = one(n);\n"
        )
    };
    let first = hashes("instance", &of(2, 9));
    let (item, number) = ("m.one[m.Item]#claims", "m.one[Int]#claims");
    assert!(first.contains_key(item) && first.contains_key(number), "{first:?}");
    assert_eq!(first, hashes("instance-again", &of(2, 9)));
    let generic = hashes("instance-generic", &of(3, 9));
    assert!(first[item] != generic[item] && first[number] != generic[number]);
    let of_type = hashes("instance-type", &of(2, 8));
    assert!(first[item] != of_type[item] && first[number] == of_type[number]);
}

/// A proof of a law speaks of every rule that leads to a world of its traces, and of the laws it leans on.
#[test]
fn a_line_about_a_law_changes_with_its_rules_and_the_laws_it_leans_on() {
    let of = |guard: u32, most: u32, other: &str| {
        format!(
            "state n: Int = 0;\nstate m: Int = 0;\n\
             @uses(n.write)\n@guard(n < {guard} else Full)\npub rule up() = {{ n = n + 1; }}\n\
             fn unused(a: Int) -> Int = {other};\n\
             law low(t: Trace[up]) = t.states.all(s => s.n <= {most});\n\
             law near(t: Trace[up]) = t.steps.all(it.after.n <= 20 and it.before.m == it.after.m);\n"
        )
    };
    let first = hashes("law", &of(9, 9, "a"));
    assert_eq!(first, hashes("law-again", &of(9, 9, "a")));
    let rule = hashes("law-rule", &of(8, 9, "a"));
    assert!(first["m.low"] != rule["m.low"] && first["m.near"] != rule["m.near"]);
    // `near` holds of a world that `low` allows.
    let law = hashes("law-law", &of(9, 10, "a"));
    assert!(first["m.low"] != law["m.low"] && first["m.near"] != law["m.near"]);
    assert_eq!(first, hashes("law-other", &of(9, 9, "a + 1")));
}

/// Another version of the toolchain wrote the same evidence: the file stays as it is, and `--check` passes.
#[test]
fn a_new_version_leaves_a_ledger_that_says_the_same() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-by");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), "pub fn next(n: 0..=8) -> 0..=9 = n + 1;\n").unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let ledger = prove(&loaded, &[], Options::default()).unwrap().ledger.unwrap();
    let file = dir.join("spec-lang.ledger");
    let own = format!("\"by\":\"{}\"", env!("CARGO_PKG_VERSION"));
    let by_another = ledger.to_string().replace(&own, "\"by\":\"0.0.1\"");
    assert_ne!(by_another, ledger.to_string());
    std::fs::write(&file, &by_another).unwrap();
    assert_eq!(keep(&project, &ledger).unwrap(), Kept::Unchanged);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), by_another);
    compare(&project, &ledger).unwrap();
    std::fs::write(&file, by_another.replace("\"proven\"", "\"stated\"")).unwrap();
    assert_eq!(keep(&project, &ledger).unwrap(), Kept::Written);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), ledger.to_string());
}
