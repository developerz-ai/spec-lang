//! A recursion ends with its value or with `E-RUNTIME`, never with the process.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_engine::{Halt, Interp, Value};
use spec_lang_ir::{FnId, load_sources};
use spec_lang_types::Checked;
use spec_lang_world::stack::{MAX_DEPTH, with_stack};

fn program(src: &str) -> Checked {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

/// `count(n)`, which calls itself `n` times: its value, or the message it stopped with.
fn count(n: i128) -> Result<i128, String> {
    let src = "fn count(n: Int) -> Int = if n == 0 then 0 else count(n - 1) + 1;";
    let p = program(src);
    match Interp::new(&p).unwrap().call_fn(FnId(0), &[], vec![Some(Value::Int(n))]) {
        Ok(Value::Int(n)) => Ok(n),
        Err(Halt::Fatal(d)) if d.code == "E-RUNTIME" => Err(d.message),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_deep_recursion_has_a_value_and_an_endless_one_an_error() {
    assert_eq!(with_stack(|| count(9_000)), Ok(9_000));
    let message = with_stack(|| count(100_000)).unwrap_err();
    assert!(message.contains(&format!("the evaluation is nested {MAX_DEPTH} deep")), "{message}");
}

/// What goes round is named and told at the first of its calls in the source, wherever the program came into it.
#[test]
fn what_goes_round_is_named() {
    let ping = "fn pong(n: Int) -> Int = ping(n + 1);\nfn from(n: Int) -> Int = pong(n);";
    for (src, says, at) in [
        ("fn from(n: Int) -> Int = from(n + 1) + 1;".into(), "`m.from` calls `m.from`", "from(n + 1)"),
        (format!("fn ping(n: Int) -> Int = pong(n + 1);\n{ping}"), "`m.ping` calls `m.pong` calls `m.ping`", "pong(n + 1)"),
        // A function that has an end is no part of it, also where that is what got too deep.
        (
            format!("fn deep(n: Int) -> Int = if n == 0 then 0 else deep2(n - 1);\nfn deep2(n: Int) -> Int = n.max(0);\n\
                     fn ping(n: Int) -> Int = deep(pong(n + deep(1)));\n{ping}"),
            "`m.ping` calls `m.pong` calls `m.ping`",
            "pong(n + deep(1))",
        ),
        // Of two ways round, one that it was in.
        (
            format!("fn ping(n: Int) -> Int = if n mod 2 == 0 then pong(n) else ping(n + 1);\n{ping}"),
            "`m.ping` calls `m.ping`",
            "ping(n + 1)",
        ),
        // Through a claim, and through a function value.
        (
            "type Even = Int where even(self);\nfn even(n: Int) -> Bool = half(n + 2) == 0;\nfn half(n: Even) -> Int = n;\n\
             fn from(n: Int) -> Int = half(n);"
                .into(),
            "`m.even` calls `m.half` calls `m.even`",
            "half(n + 2)",
        ),
        (
            "fn from(n: Int) -> Int = [n].map(x => from(x + 1)).size;".into(),
            "`m.from` calls `m.from`",
            "from(x + 1)",
        ),
    ] {
        let p = program(&src);
        let last = FnId(u32::try_from(src.matches("fn ").count()).unwrap() - 1);
        let stopped = || match Interp::new(&p).unwrap().call_fn(last, &[], vec![Some(Value::Int(1))]) {
            Err(Halt::Fatal(d)) => (d.message, d.span.unwrap()),
            other => panic!("{other:?}: {src}"),
        };
        let (message, span) = with_stack(stopped);
        assert_eq!(message, format!("{says}: the evaluation is nested {MAX_DEPTH} deep"));
        assert_eq!(&src[span.lo as usize..span.hi as usize], at, "{src}");
    }
}

#[test]
fn a_thread_with_a_small_stack_stops_sooner() {
    assert_eq!(count(20), Ok(20));
    assert!(count(9_000).unwrap_err().contains("nested 150 deep"));
}

/// Whose the rows are is asked before a body, so a round of such questions comes to no body that counts it. The check
/// refuses this one; the engine ends whatever it is given.
#[test]
fn rows_that_ask_without_end_stop_like_a_deep_call() {
    let src = "type Note(owner: Int);\n\
        @access(known -> read)\nstate notes: Map[Int, Note] = Map(1 -> Note(1));\n\
        @access(true)\nfn known(by: Int) -> Bool = notes.size > 0;";
    let p = program(src);
    let stopped = || match Interp::new(&p).unwrap().call_fn(FnId(0), &[], vec![Some(Value::Int(1))]) {
        Err(Halt::Fatal(d)) => (d.code, d.message),
        other => panic!("{other:?}"),
    };
    let (code, message) = with_stack(stopped);
    assert!(code == "E-RUNTIME" && message.contains(&format!("nested {MAX_DEPTH} deep")), "{code}: {message}");
}

/// A claim holds of a record for good once it was asked: 3,000 links are 3,000 answers, not 4,500,000, for which no
/// budget of steps is enough.
#[test]
fn a_chain_costs_what_its_links_do() {
    let src = "type Link(no: Int where self * 2 + 1 > self - 1 and self mod 7 < 7, next: Option[Link]);\n\
        fn chain(n: Int) -> Int = {\n\
          var x: Option[Link] = none; for i in 0..<n { x = Some(Link(i, x)); } return if x == none then 0 else n; }";
    let p = program(src);
    let chain = || {
        let mut it = Interp::new(&p).unwrap();
        let before = it.steps_left();
        assert_eq!(it.call_fn(FnId(0), &[], vec![Some(Value::Int(3_000))]).unwrap(), Value::Int(3_000));
        before - it.steps_left()
    };
    let steps = with_stack(chain);
    assert!(steps < 200_000, "{steps} steps");
}

/// A value that nests too deep stops as a call does.
#[test]
fn a_deep_value_stops_like_a_deep_call() {
    let src = "type Nat = Zero | Next(of: Nat);\n\
        fn nat(n: Int) -> Nat = { var x = Zero; for i in 1..=n { x = Next(x); } return x; }";
    let p = program(src);
    let nat = |n: i128| Interp::new(&p).unwrap().call_fn(FnId(0), &[], vec![Some(Value::Int(n))]);
    assert!(nat(20).is_ok());
    let Err(Halt::Fatal(d)) = nat(1_000) else { panic!("it has a value") };
    assert_eq!(d.code, "E-RUNTIME");
    assert!(d.message.contains("nested 150 deep"), "{}", d.message);
}
