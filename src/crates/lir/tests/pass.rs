//! The hash that says whether two versions of a program lead a run of a task the same way (`src/print/pass.rs`).

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_lir::print::{pass, pass_hash};
use spec_lang_types::Checked;

const SHOP: &str = "const RATE: Int = 2;
type Small = Int where self < 100;
fn price(n: Int) -> Int = n * RATE;
state paid: Int = 0;
rule pay(n: Small) = { paid = paid + n; }
@assume(\"a sum that is paid twice is given back\")
@retry(3, backoff: 1s)
task buy(n: Int) = { let sum: Small = price(n); pay(sum); }
rule go(n: Int) = { buy.start(n); }
";

/// The text of the pass of `buy`, and its hash.
fn pass_of(source: &str) -> (String, String) {
    let p = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), source.to_string())]);
    let p = p.unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap_or_else(|ds| panic!("{ds:?}"));
    let kernel = lir.kernel.as_ref().unwrap();
    let buy = kernel.runs.iter().find(|r| lir.rule(r.task).info.name == "buy").unwrap();
    let text = pass(&lir, buy);
    let numbered = ["step#", "claim#", "[#"];
    assert!(numbered.iter().all(|n| !text.contains(n)), "a number that hangs on the rest: {text}");
    (text, pass_hash(&lir, buy))
}

fn with(old: &str, new: &str) -> (String, String) {
    assert_eq!(SHOP.matches(old).count(), 1, "{old}");
    pass_of(&SHOP.replace(old, new))
}

#[test]
fn a_pass_is_another_when_something_it_evaluates_is() {
    let shop = pass_of(SHOP);
    let changed = [
        ("a step more", with("pay(sum); }", "pay(sum); pay(sum); }")),
        ("a fn it calls", with("n * RATE", "n * RATE + 1")),
        ("a constant of that fn", with("Int = 2;", "Int = 3;")),
        ("a claim of its own", with("self < 100", "self < 99")),
        ("how often it is tried", with("@retry(3,", "@retry(4,")),
        ("how long it waits", with("1s", "2s")),
    ];
    for (what, (_, hash)) in &changed {
        assert_ne!(*hash, shop.1, "{what}");
    }
}

#[test]
fn a_pass_is_the_same_when_the_rest_of_the_program_is_not() {
    let shop = pass_of(SHOP);
    let more = "const FIRST: Int = 7;
fn other(n: Int) -> Int = n + FIRST;
state seen: Int = 0;
rule see(n: Int where self > 3) = { seen = other(n); }
task look(n: Int) = { see(n); see(n + 1); }
rule start(n: Int) = { look.start(n); }
";
    assert_eq!(pass_of(&format!("{more}{SHOP}")), shop, "others before it");
    assert_eq!(
        with("paid = paid + n;", "paid = paid + n + 1;"),
        shop,
        "a rule that a step calls: the journal has what it gave"
    );
}
