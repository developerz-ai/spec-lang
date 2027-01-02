//! What owes no `DivByZero` never fails with one. The rule of the check stage is of the text alone
//! (`docs/idea/30-type-rules.md`, Fails), so here every small condition around a division is written, and those that the
//! check asks nothing of are run with every divisor near 0.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::{CheckFailure, check};
use spec_lang_engine::{Halt, Interp, Value};
use spec_lang_ir::{FnId, load_sources};
use spec_lang_types::Checked;
use std::collections::BTreeSet;

/// So many of the conditions are one comparison, as it is and denied.
const ALONE: usize = 72;

const DIVISORS: std::ops::RangeInclusive<i128> = -3..=3;

/// Conditions on `b`: each comparison with -1, 0 and 1, either way round, alone and joined with one that says nothing
/// of `b` or with another of it.
fn conditions() -> Vec<String> {
    let mut one = Vec::new();
    for op in ["==", "!=", "<", "<=", ">", ">="] {
        for n in ["-1", "0", "1"] {
            one.push(format!("b {op} {n}"));
            one.push(format!("{n} {op} b"));
        }
    }
    let mut out = one.clone();
    out.extend(one.iter().map(|c| format!("not ({c})")));
    for joined in ["and", "or", "implies"] {
        out.extend(one.iter().map(|c| format!("({c}) {joined} a > 5")));
        out.extend(one.iter().map(|c| format!("a > 5 {joined} ({c})")));
        out.extend(
            one.iter().step_by(5).flat_map(|c| one.iter().step_by(7).map(move |d| format!("({c}) {joined} ({d})"))),
        );
    }
    out.extend(["-1 < b < 1", "0 < b < 3", "-3 <= b < 0"].map(String::from));
    out
}

/// A program with a function for each way to put a division under a condition, those left out that `skip` names.
fn program(skip: &BTreeSet<String>) -> (String, Vec<String>) {
    let (mut text, mut names) = (String::new(), Vec::new());
    for (i, c) in conditions().iter().enumerate() {
        let bodies = [
            format!("if {c} then a mod b else a"),
            format!("if {c} then a else a mod b"),
            format!("{{ if {c} {{ return a.div(b, floor); }} return a; }}"),
            format!("{{ let k = b; if {c} {{ return a; }} else {{ return a mod b + 0 * k; }} }}"),
            format!("if ({c}) and a mod b == 0 then 1 else 0"),
            format!("if ({c}) or a mod b == 0 then 1 else 0"),
            format!("if ({c}) implies a mod b == 0 then 1 else 0"),
            format!("if {c} then a mod (b + 1) else a"),
            format!("if {c} then a else a mod (1 + b)"),
            format!("if {c} then a mod (b + b) else a mod (2 * b)"),
            format!("{{ let k = b + 0; if {c} {{ return a mod (3 * b + b * b); }} return a mod (k * k + 1); }}"),
            format!("{{ if {c} {{ let k = b * 2; return a mod (k + 1); }} return a; }}"),
        ];
        let mut under = |k: usize, note: &str, body: &str| {
            let name = format!("f{i}_{k}");
            if !skip.contains(&name) {
                let end = if body.starts_with('{') { "" } else { ";" };
                text.push_str(&format!("{note}pub fn {name}(a: Int, b: Int) -> Int = {body}{end}\n"));
                names.push(name);
            }
        };
        // A sum, a product and a right side with each comparison alone is enough.
        let enough = bodies.iter().enumerate().take(if i < ALONE { 12 } else { 4 });
        enough.for_each(|(k, body)| under(k, "", body));
        under(bodies.len(), &format!("@pre({c})\n"), "a mod b");
    }
    (text, names)
}

fn checked(text: &str) -> Result<Checked, Box<CheckFailure>> {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    check(loaded.unwrap_or_else(|f| panic!("{}", f.render())))
}

#[test]
fn what_owes_nothing_never_divides_by_zero() {
    let (text, all) = program(&BTreeSet::new());
    let failure = checked(&text).unwrap_err();
    let of = |code: &str| -> BTreeSet<String> {
        let errors = failure.errors.iter().filter(|e| e.code == code);
        errors.filter_map(|e| Some(e.decl.as_ref()?.rsplit('.').next()?.to_string())).collect()
    };
    // A `@pre` that says nothing, `b < 1 and b > 1`, is refused for that.
    let (owed, empty) = (of("E-FAIL-UNDECLARED"), of("E-VACUOUS"));
    let other = failure.errors.iter().find(|e| !["E-FAIL-UNDECLARED", "E-VACUOUS"].contains(&e.code));
    assert!(other.is_none(), "{other:?}");
    let (text, names) = program(&owed.union(&empty).cloned().collect());
    let p = checked(&text).unwrap_or_else(|f| panic!("{:?}", f.errors));
    for (i, name) in names.iter().enumerate() {
        for (a, b) in [3, 7].into_iter().flat_map(|a| DIVISORS.map(move |b| (a, b))) {
            let given = vec![Some(Value::Int(a)), Some(Value::Int(b))];
            let got = Interp::new(&p).unwrap().call_fn(FnId(i as u32), &[], given);
            // A call that its `@pre` rules out never gets to the division.
            let is_ruled_out = matches!(&got, Err(Halt::Fatal(d)) if d.code == "E-CLAIM-PRE");
            assert!(got.is_ok() || is_ruled_out, "{name}({a}, {b}): {:?}", got.err());
        }
    }
    // Neither side is empty: the rule sees some and leaves some.
    assert!(names.len() > 100 && owed.len() > 100, "{} owe nothing, {} of {} do", names.len(), owed.len(), all.len());
}

/// What the type of a part does not say is owed.
#[test]
fn what_may_be_zero_is_owed() {
    let may_be_zero = [
        "(a: Int, xs: List[Int]) -> Int = a mod xs.size",
        "(a: Int, b: -3..=3) -> Int = a mod (b + 1)",
        "(a: Int, b: 0..=3) -> Int = a mod (b + b)",
        "(a: Int, b: 0..=3) -> Int = a mod (2 * b)",
        "(a: u8, b: u8) -> u8 = if b > 0 then a mod (b + b) else a",
        "[n: Int](a: Int) -> Int = a mod n",
        "[n: Int](a: Int) -> Int = if n >= 0 then a mod n else a",
    ];
    for f in may_be_zero {
        let failure = checked(&format!("pub fn f{f};")).err().unwrap_or_else(|| panic!("nothing is owed: {f}"));
        assert_eq!(failure.errors[0].code, "E-FAIL-UNDECLARED", "{f}: {:?}", failure.errors);
    }
    let never = [
        "(a: Int, xs: List[Int]) -> Int = a mod (xs.size + 1)",
        "(a: Int, b: 0..=3) -> Int = a mod (b + 1)",
        "(a: Int, b: 1..=3) -> Int = a mod (2 * b)",
        "[n: Int](a: Int) -> Int = if n > 0 then a mod (2 * n) else a mod 3",
    ];
    for f in never {
        assert!(checked(&format!("pub fn f{f};")).is_ok(), "{f}");
    }
}
