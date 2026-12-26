//! What the check says always holds, or never does, is so of every value. The rule is of the text alone
//! (`docs/idea/30-type-rules.md`, Conditions), so here conditions of every small shape are written, and those that it
//! speaks of are asked of all values there are; of an `Int`, which has no end, of the last one that a run can count.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::{CheckFailure, check, lint};
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::{FnId, load_sources};
use spec_lang_types::Checked;

const PARAMS: &str = "(a: 0..=3, b: 0..=3, c: Bool, n: Int, t: Text)";

/// Of a number that grows too large.
const TOO_LARGE: &str = "beyond the engine's 128-bit range";

/// Comparisons of `a` and `b` with each other and with every number about their ends, a `Bool`, and two of them joined.
fn conditions() -> Vec<String> {
    let ops = ["==", "!=", "<", "<=", ">", ">="];
    let mut one = vec!["c".to_string(), "true".into(), "b in [1, 2]".into(), "a - a == 0".into()];
    for op in ops {
        one.extend(["-1", "0", "1", "3", "4", "a", "b", "a + b"].map(|x| format!("a {op} {x}")));
        one.extend([format!("0 {op} a"), format!("4 {op} a"), format!("a + 1 {op} a + 1")]);
    }
    one.extend(["0 <= a <= 3", "0 < a < 3", "3 < a <= 9", "0 <= a <= b", "a < 1 <= b", "b <= b < b"].map(String::from));
    // Two texts that differ in their spaces alone, and a condition laid out in two ways.
    one.extend(
        [r#"t == "a b""#, r#"t == "a  b""#, r#"t != "a b""#, r#""a b" == "a  b""#, "a<=b", "a  <=  b"]
            .map(String::from),
    );
    // The first is no answer of the greatest number there is, and neither is `-n` of the least.
    one.extend(
        ["n + 1 == 0", "n + 1 == n + 1", "n + 1 != n + 1", "-n == -n", "n * 0 == 0", "n == n"].map(String::from),
    );
    let mut out = one.clone();
    for joined in ["and", "or", "implies"] {
        for (i, x) in one.iter().enumerate() {
            out.extend(one.iter().skip(i % 3).step_by(3).map(|y| format!("({x}) {joined} ({y})")));
        }
    }
    let of_not: Vec<_> = out.iter().step_by(7).map(|c| format!("not ({c})")).collect();
    let of_three = out.iter().step_by(11).map(|c| format!("(a != 2 or c) and ({c}) and (not c or a > 1)"));
    out.extend(of_not.into_iter().chain(of_three.collect::<Vec<_>>()));
    out
}

/// Whether a condition is of `n`, which has no end.
fn has_n(condition: &str) -> bool {
    condition.split(|c: char| !c.is_alphanumeric()).any(|word| word == "n")
}

fn checked(text: String) -> Result<Checked, Box<CheckFailure>> {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    check(loaded.unwrap_or_else(|f| panic!("{}", f.render())))
}

/// What each condition gives of every value, `None` where a number grows too large.
fn answers(all: &[String]) -> Vec<Vec<Option<bool>>> {
    let text = all.iter().enumerate().map(|(i, c)| format!("pub fn f{i}{PARAMS} -> Bool = {c};\n")).collect();
    let p = checked(text).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let mut run = Interp::new(&p).unwrap();
    let mut values = Vec::new();
    let (ends, texts) = ([-1, i128::MAX, 0, i128::MIN], ["a b", "a  b", "ab", "a b"]);
    for (a, b) in (0..=3).flat_map(|a| (0..=3).map(move |b| (a, b))) {
        // Each of the four numbers and texts beside each `a`, and beside each `b`.
        let i = (a + b) as usize % 4;
        let beside = |c| [Value::Int(a), Value::Int(b), Value::Bool(c), Value::Int(ends[i]), Value::text(texts[i])];
        values.extend([true, false].map(beside));
    }
    let mut asked = |(i, c): (usize, &String)| {
        let mut of = |v: &[Value; 5]| match run.call_fn(FnId(i as u32), &[], v.iter().cloned().map(Some).collect()) {
            Ok(Value::Bool(is)) => Some(is),
            Err(e) if has_n(c) && format!("{e:?}").contains(TOO_LARGE) => None,
            other => panic!("`{c}` of {v:?} gives no answer: {other:?}"),
        };
        values.iter().map(&mut of).collect()
    };
    all.iter().enumerate().map(&mut asked).collect()
}

#[test]
fn what_is_said_of_a_condition_is_so_of_every_value() {
    let all = conditions();
    let answers = answers(&all);
    let rules = all.iter().enumerate().map(|(i, c)| format!("@guard({c} else No)\npub rule r{i}{PARAMS} = {{}}\n"));
    let failure = checked(rules.collect()).unwrap_err();
    let (mut always, mut never) = (0, 0);
    let mut told = vec![false; all.len()];
    for e in &failure.errors {
        assert_eq!(e.code, "E-VACUOUS", "{e:?}");
        let i: usize = e.decl.as_ref().unwrap().rsplit(".r").next().unwrap().parse().unwrap();
        told[i] = true;
        if e.message.starts_with("this always holds") {
            always += 1;
            assert!(answers[i].iter().all(|x| *x == Some(true)), "`{}` does not always hold", all[i]);
        } else if e.message.starts_with("this never holds") {
            never += 1;
            assert!(answers[i].iter().all(|x| *x != Some(true)), "`{}` may hold", all[i]);
        } else {
            assert!(e.message.starts_with("both sides are one"), "{e:?}");
        }
    }
    let is_settled = |i: &usize| [true, false].iter().any(|is| answers[*i].iter().all(|x| *x == Some(*is)));
    // `@guard(true else No)` is nobody's slip, and a warning.
    let missed = (0..all.len()).filter(|i| is_settled(i) && !told[*i]).map(|i| &all[i]).filter(|c| *c != "true");
    let missed: Vec<_> = missed.collect();
    println!("{} conditions: {always} always hold, {never} never do; missed {}", all.len(), missed.len());
    assert!(always > 1_000 && never > 1_000, "{always} and {never}");
    // Each comparison of one value with a number is seen through, alone and with another of the same value. That one of
    // two holds, as where `0 < a < 3` does not, it does not follow.
    let of_one = |c: &str| !has_n(c) && !["b", "c", "- a", "+", "< a <"].iter().any(|x| c.contains(x));
    let of_one: Vec<_> = missed.iter().filter(|c| of_one(c)).collect();
    assert!(of_one.is_empty(), "{of_one:?}");
}

/// What a body does is a warning, with the same words.
#[test]
fn a_body_is_warned() {
    let warned = |body: &str| {
        let text =
            format!("const DEBUG = false;\npub fn f(a: 0..=3, b: Int, xs: List[Int], t: Text) -> Int = {{ {body} }}\n");
        let p = checked(text).unwrap_or_else(|f| panic!("{body}: {:?}", f.errors));
        let idle = lint(&p.prog, &p.typed).into_iter().filter(|d| d.code == "W-LINT-IDLE").count();
        (idle, body.to_string())
    };
    for body in [
        "if a >= 0 { return 1; } return b;",
        "if a > 3 { return 1; } return b;",
        "if b > 1 { return 1; } else if b > 1 { return 2; } return 3;",
        "return b - b;",
        "return b * 0;",
        "for x in xs { return x; } return b;",
        "while b > 1 { return b; } return a;",
        "var n = 1; if b > 1 { n = 2; } else { n = 3; } return n;",
        "return if b > 1 or b > 1 then 1 else 2;",
        "return if b + 1 > 1 or b + 1 > 1 then 1 else 2;",
        "return (a + 1) * 0;",
    ] {
        assert_eq!(warned(body), (1, body.into()));
    }
    for body in [
        "if DEBUG { return 1; } return b;",
        "if xs.size > 0 { return 1; } return b;",
        "if b > 1 { return 1; } else if b > 2 { return 2; } return 3;",
        "return b - a;",
        "for x in xs { if x > 1 { return x; } } return b;",
        "while true { if b > 1 { return b; } }",
        "var n = 1; if b > 1 { n = 2; } return n;",
        "var n = 1; for x in xs { n = n + x; } return n;",
        "return (b + 1) * 0;",
        "return (b + 1) - (b + 1);",
        "if b + 1 > 0 or true { return 1; } return b;",
        "return if t == \"a  b\" or t == \"a b\" then 1 else 2;",
        "var n = 1; let of = xs.map(it + n).sum(); n = 2; return of + n;",
    ] {
        assert_eq!(warned(body), (0, body.into()));
    }
}
