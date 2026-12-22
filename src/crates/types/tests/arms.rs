//! The arms of a `match`: every value has one, and every arm has a value.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_types::infer;
use support::program;

const TYPES: &str = "
type Seat = Free | Held(by: Text, row: 1..=3) | Sold(to: Text);
type Point(x: Int, on: Bool);
type Pair[A, B](first: A, second: B);
type Late(by: Int);
state seats: Map[Int, Seat];
rule sell(n: Int) -> Bool = { if n > 9 { fail Late(by: n); } seats.remove(n); return true; }
rule open(n: Int, seat: Seat) = { seats[n] = seat; }
";

/// What is said of `match` over a value of type `of` with these arms: a code and the message, or the note of a dead arm.
fn said(of: &str, arms: &str) -> Vec<String> {
    let arms: String = arms.split(" | ").map(|a| format!("{a} => 1; ")).collect();
    let p = program(&format!("{TYPES}\nfn f(v: {of}, n: Int) -> Int = match v {{ {arms}}}"));
    infer(&p).1.iter().map(say).collect()
}

fn say(d: &Diag) -> String {
    let what = if d.code == "E-MATCH-DEAD" { d.notes.join("; ") } else { d.message.clone() };
    format!("{}: {what}", d.code)
}

#[test]
fn a_value_without_an_arm_is_named_as_the_arm_to_write() {
    for (of, arms, missing) in [
        ("Seat", "Free | Sold(_)", "`Held(_, _)`"),
        ("Seat", "Sold(_)", "`Free`, `Held(_, _)`"),
        ("Seat", "Free | Sold(_) | Held(_, 2)", "`Held(_, 1)`, `Held(_, 3)`"),
        ("Seat", "Free | Sold(\"ana\") | Held(row: 1..=3)", "`Sold(_)`"),
        ("Bool", "true", "`false`"),
        ("Option[Bool]", "none | Some(true)", "`Some(false)`"),
        ("Option[Option[Bool]]", "none | Some(Some(_))", "`Some(none)`"),
        ("(Bool, Seat)", "(true, _) | (_, Free) | (_, Sold(_))", "`(false, Held(_, _))`"),
        ("1..=9", "1 | 2..=5 | 7", "`6`, `8..=9`"),
        ("0..<4", "0 | 1 | 2", "`3`"),
        ("Point", "Point(on: true)", "`Point(_, false)`"),
        ("Pair[Bool, Option[Seat]]", "Pair(true, _) | Pair(second: none)", "`Pair(false, Some(_))`"),
        // A name in scope takes one value, and nobody says which.
        ("1..=2", "1 | n", "`2`"),
    ] {
        assert_eq!(said(of, arms), [format!("E-MATCH-MISSING: no arm takes {missing}")], "{of}: {arms}");
    }
}

#[test]
fn a_type_without_an_end_needs_an_arm_for_the_rest() {
    let rest = ["E-MATCH-MISSING: no arm takes the other values"];
    for (of, arms) in [("Int", "1 | 2"), ("Int", "n"), ("Text", "\"a\" | \"b\""), ("List[Int]", "m")] {
        assert_eq!(said(of, arms), if arms == "m" { &rest[..0] } else { &rest[..] }, "{of}: {arms}");
    }
    assert_eq!(said("(Bool, Int)", "(true, _) | (_, 0)"), ["E-MATCH-MISSING: no arm takes `(false, _)`"]);
    assert!(said("Int", "0 | m").is_empty());
}

#[test]
fn an_arm_that_never_runs_is_told_with_the_one_that_takes_its_values() {
    let one = |by: &str| format!("E-MATCH-DEAD: `{by}` before it takes all its values");
    let all = "E-MATCH-DEAD: those before it take all its values".to_string();
    for (of, arms, dead) in [
        ("Seat", "Free | Held(_, _) | Sold(_) | Free", one("Free")),
        ("Seat", "Free | Held(_, _) | Sold(_) | _", all.clone()),
        ("Seat", "Free | Held(_, _) | Held(_, 1) | Sold(_)", one("Held(_, _)")),
        ("Bool", "true | false | _", all.clone()),
        ("Int", "1..=5 | 3 | _", one("1..=5")),
        ("Int", "1..=5 | 6..=9 | 4..=7 | _", all.clone()),
        ("Text", "\"a\" | \"a\" | _", one("\"a\"")),
        ("1..=3", "1 | 2 | 3 | n", all),
        ("1..=3", "7 | _", "E-MATCH-DEAD: no value of the type is like that".into()),
    ] {
        assert_eq!(said(of, arms), [dead], "{of}: {arms}");
    }
}

#[test]
fn a_reply_an_event_and_what_was_caught_have_arms_for_each_way_they_end() {
    let said = |body: &str| {
        let p = program(&format!("{TYPES}\n{body}"));
        infer(&p).1.iter().map(say).collect::<Vec<_>>()
    };
    let law = |asks: &str| format!("law l(t: Trace[sell | open]) = t.steps.all(s => {{ return match {asks} }});");
    assert!(said(&law("s.reply { Ok(_) => true; Err(_) => false; }")).is_empty());
    assert_eq!(said(&law("s.reply { Ok(_) => true; }")), ["E-MATCH-MISSING: no arm takes `Err(_)`"]);
    assert!(said(&law("s.event { sell(_) => true; open(_, _) => false; }")).is_empty());
    assert_eq!(
        said(&law("s.event { open(n: 1) => true; sell(_) => true; }")),
        ["E-MATCH-MISSING: no arm takes `open(_, _)`"]
    );
    let caught = |arms: &str| format!("rule r() = {{ match try_call(sell(1)) {{ {arms} }} }}");
    assert!(said(&caught("Ok(true) => {} Ok(false) => {} Err(Late(1)) => {} Err(_) => {}")).is_empty());
    assert_eq!(said(&caught("Ok(_) => {} Err(Late(by)) => {}")), ["E-MATCH-MISSING: no arm takes `Err(_)`"]);
}

/// The arms it offers, put where it says, leave nothing to say.
#[test]
fn the_edit_writes_the_arms_that_are_missing() {
    let text = format!(
        "{TYPES}
fn f(s: Seat) -> Int = match s {{ Free => 0; }}
fn g(n: Int, on: Bool) -> Int = match (n, on) {{
  (0, _) => 0;
}}
rule r(n: Int) = {{
  match seats.get(n) {{
    none => {{ return; }}
    Some(Held(_, 2)) => {{ seats[n] = Free; }}
  }}
}}"
    );
    let mut edits: Vec<_> = infer(&program(&text)).1.into_iter().flat_map(|d| d.edits).collect();
    assert_eq!(edits.len(), 3);
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.lo));
    let mut mended = text;
    for e in edits {
        mended.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text);
    }
    for arm in [
        " Held(by, row) => ?on_held; Sold(to) => ?on_sold;",
        " _ => ?on_rest;",
        " Some(Free) => ?on_some_free; Some(Held(by, 1)) => ?on_some_held_1; Some(Held(by, 3)) => ?on_some_held_3;",
    ] {
        assert!(mended.contains(arm), "{arm} is not in {mended}");
    }
    let left = infer(&program(&mended)).1;
    assert!(left.is_empty(), "{mended}\n{left:#?}");
}

/// A name that means something there would compare, so an arm that is offered does not bind it.
#[test]
fn an_arm_that_is_offered_binds_no_name_in_scope() {
    let arm = |line: &str| {
        let p = program(&format!(
            "type Seat = Free | Held(by: Text, row: Int) | Swap(a: Pair, b: Pair);\ntype Pair(by: Text);\n{line}"
        ));
        infer(&p).1.into_iter().flat_map(|d| d.edits).map(|e| e.text).collect::<String>()
    };
    let missing = "match s { Free => 0; Swap(_, _) => 1; }";
    assert_eq!(arm(&format!("fn f(s: Seat) -> Int = {missing}")), " Held(by, row) => ?on_held;");
    assert_eq!(arm(&format!("fn f(s: Seat, by: Int) -> Int = {missing}")), " Held(_, row) => ?on_held;");
    assert_eq!(arm(&format!("state row: Int = 0;\nfn f(s: Seat) -> Int = {missing}")), " Held(by, _) => ?on_held;");
    let twice = "fn f(s: Seat) -> Int = match s { Free => 0; Held(_, _) => 1; Swap(Pair(\"a\"), Pair(\"a\")) => 2; }";
    assert_eq!(arm(twice), " Swap(a, b) => ?on_swap;");
}

/// A pattern over the values of `(Bool, Option[1..=3])`, and whether it matches one.
#[derive(Clone, Copy)]
struct Part {
    on: Option<bool>,
    /// `_`, `none`, `Some(_)`, or `Some` of a range.
    of: Option<Option<Option<(i64, i64)>>>,
}

impl Part {
    fn matches(self, on: bool, of: Option<i64>) -> bool {
        self.on.is_none_or(|x| x == on)
            && match (self.of, of) {
                (None, _) | (Some(None), None) | (Some(Some(None)), Some(_)) => true,
                (Some(Some(Some((lo, hi)))), Some(n)) => lo <= n && n <= hi,
                _ => false,
            }
    }

    fn text(self) -> String {
        let on = self.on.map_or("_".into(), |b| b.to_string());
        let of = match self.of {
            None => "_".into(),
            Some(None) => "none".into(),
            Some(Some(None)) => "Some(_)".into(),
            Some(Some(Some((lo, hi)))) if lo == hi => format!("Some({lo})"),
            Some(Some(Some((lo, hi)))) => format!("Some({lo}..={hi})"),
        };
        format!("({on}, {of})")
    }
}

/// Against the definition: every value is held against every arm.
#[test]
fn the_answer_is_that_of_trying_every_value() {
    let mut state = 11u64;
    let mut below = |n: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % n
    };
    let values: Vec<(bool, Option<i64>)> =
        [false, true].into_iter().flat_map(|on| [None, Some(1), Some(2), Some(3)].map(|of| (on, of))).collect();
    let (mut whole, mut wrong) = (0, 0);
    for round in 0..400 {
        let part = |below: &mut dyn FnMut(u64) -> u64| {
            let on = [None, Some(true), Some(false)][below(3) as usize];
            let (a, b) = (1 + below(3) as i64, 1 + below(3) as i64);
            let of = [None, Some(None), Some(Some(None)), Some(Some(Some((a.min(b), a.max(b)))))][below(4) as usize];
            Part { on, of }
        };
        let arms: Vec<Part> = (0..=below(6)).map(|_| part(&mut below)).collect();
        let first = |(on, of): &(bool, Option<i64>)| arms.iter().position(|a| a.matches(*on, *of));
        let reached: Vec<Option<usize>> = values.iter().map(first).collect();
        let missing = reached.contains(&None);
        let dead = (0..arms.len()).filter(|i| !reached.contains(&Some(*i))).count();
        // An arm behind `(_, _)` is refused before anything is typed.
        let all = |a: &Part| a.on.is_none() && a.of.is_none();
        if arms.iter().rev().skip(1).any(all) {
            continue;
        }
        let texts: Vec<String> = arms.iter().map(|a| a.text()).collect();
        let found = said("(Bool, Option[1..=3])", &texts.join(" | "));
        let count = |code: &str| found.iter().filter(|s| s.starts_with(code)).count();
        assert_eq!(count("E-MATCH-MISSING"), usize::from(missing), "round {round}: {texts:?}: {found:?}");
        assert_eq!(count("E-MATCH-DEAD"), dead, "round {round}: {texts:?}: {found:?}");
        whole += usize::from(!missing && dead == 0);
        wrong += usize::from(missing || dead > 0);
        // The arms it offers are enough, and each has a value.
        if missing && dead == 0 && !found[0].ends_with(" and more") {
            let arms =
                found[0].trim_start_matches("E-MATCH-MISSING: no arm takes ").replace("`, `", " | ").replace('`', "");
            assert!(
                said("(Bool, Option[1..=3])", &format!("{} | {arms}", texts.join(" | "))).is_empty(),
                "{texts:?} {arms}"
            );
        }
    }
    assert!(whole > 15 && wrong > 150, "{whole} {wrong}");
}
