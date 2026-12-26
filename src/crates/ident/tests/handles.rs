//! Handles, as printed and as written back.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ident::{HandleError, Prefix, Space};
use support::*;

#[test]
fn a_handle_is_a_letter_and_twelve_digits() {
    let p = module(
        "fn one() -> Int = 1;\nlaw l(t: Trace[r]) = t.states.all(it.n < 2);\nstate n: Int = 0;\nrule r() = { n = 1; }\ntest runs = { r(); }",
    );
    let index = index(&p);
    let letters: Vec<String> = index.decls.iter().map(|d| d.handle().to_string()[..2].to_string()).collect();
    assert_eq!(letters, ["b:", "l:", "b:", "b:", "t:"]);
    let one = index.by_name("m.one").unwrap();
    assert_eq!(one.handle().to_string(), format!("b:{}", &one.body.to_string()[..12]));
    assert_eq!(one.iface_handle().to_string(), format!("i:{}", &one.iface.to_string()[..12]));
    assert!(index.program().to_string().starts_with("g:"));
}

#[test]
fn a_few_digits_find_it_again() {
    let p = module("fn one() -> Int = 1;\nfn two() -> Int = 2;\nfn also_two() -> Int = 2;");
    let index = index(&p);
    let names =
        |handle: &str| index.by_handle(handle).map(|found| found.iter().map(|d| d.name.clone()).collect::<Vec<_>>());
    let one = index.by_name("m.one").unwrap();
    for digits in [4, 12, 64] {
        assert_eq!(names(&format!("b:{}", &one.body.to_string()[..digits])).unwrap(), ["m.one"]);
    }
    assert_eq!(names(&one.iface_handle().to_string()).unwrap(), ["m.one"]);
    // Two bodies that say the same have one handle.
    assert_eq!(names(&index.by_name("m.two").unwrap().handle().to_string()).unwrap(), ["m.two", "m.also_two"]);
    // The letter counts.
    let wrong = format!("i:{}", one.body);
    assert_eq!(names(&wrong), Err(HandleError::Unknown(wrong.clone())));
}

#[test]
fn a_prefix_of_two_hashes_is_not_enough() {
    let handle = |first: u8, second: u8| {
        let mut hash = [0; 32];
        (hash[0], hash[2]) = (first, second);
        spec_lang_ident::Handle { space: Space::Fix, hash: spec_lang_ident::Hash(hash) }
    };
    let items = [(handle(1, 1), "a"), (handle(1, 2), "b"), (handle(3, 0), "c")];
    let find = |text: &str| text.parse::<Prefix>().unwrap().find(items);
    assert_eq!(find("f:0100"), Err(HandleError::Ambiguous("f:0100".into())));
    assert_eq!((find("f:010001"), find("f:0300")), (Ok(vec!["a"]), Ok(vec!["c"])));
}

#[test]
fn what_is_no_handle_is_refused() {
    let long = format!("b:{}", "0".repeat(65));
    for text in ["", "b", "b:", "b:41f", "x:41f0", "bb:41f0", "b:41F0", "b:41g0", "b 41f0", "b:41f0 ", long.as_str()] {
        assert_eq!(text.parse::<Prefix>(), Err(HandleError::Malformed(text.into())), "{text}");
    }
}
