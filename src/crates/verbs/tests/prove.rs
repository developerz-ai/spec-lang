//! The evidence of a program: what a line of the ledger is about is in its hash.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_verbs::prove::{Options, prove};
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
