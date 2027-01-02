//! Whether the next try of a task asks under the same key, where a function makes the key or asks. What a function gives is
//! remembered for the next call of it, and that one may be given something else in the part that the key is made of.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_check::check;
use spec_lang_ir::load_sources;

const WORLD: &str = r#"
use http;

const BANK: Url = url"https://bank.example/charges";

type Pair(key: Text, note: Text);

type Row(key: Text, pair: Pair);

state months: Map[Int, Int];
state seen: Set[Int];

rule renewed(n: Int) = { months[n] = 2; }

rule mark(n: Int) = { seen.insert(n); }

fn key_of(x: Pair) -> Text = x.key;

fn inner(x: Row) -> Text = x.pair.key;

fn pick(name: Text, a: Text, b: Text) -> Text = Map("a" -> a, "b" -> b)[name];

fn by_id(all: Map[Text, Text]) -> Text = all["id"];

fn known(n: Int) -> Int = {
  if not (n in seen) { fail Strange; }
  return 1;
}

fn keyed(key: Text) -> Map[Text, Text] = Map("Idempotency-Key" -> key);
"#;

/// The keys of two calls: what the function gives for the first is the same in each try, and for the second drawn anew.
const ANOTHER: &[(&str, &str)] = &[
    (r#"key_of(Pair("a-{n}", note: drawn))"#, r#"key_of(Pair(drawn, note: "a"))"#),
    (r#"inner(Row("a", pair: Pair("a-{n}", note: drawn)))"#, r#"inner(Row("a", pair: Pair(drawn, note: "a")))"#),
    (r#"pick("a", a: "a-{n}", b: drawn)"#, r#"pick("b", a: "a-{n}", b: drawn)"#),
    (r#"by_id(Map("id" -> "a-{n}", "by" -> drawn))"#, r#"by_id(Map("id" -> drawn, "by" -> "a"))"#),
];

const THE_SAME: &[(&str, &str)] = &[
    (r#"key_of(Pair("a-{n}", note: drawn))"#, r#"key_of(Pair("b-{n}", note: drawn))"#),
    (r#"pick("a", a: "a-{n}", b: drawn)"#, r#"pick("a", a: "b-{n}", b: drawn)"#),
    (r#"by_id(Map("id" -> "a-{n}", "by" -> drawn))"#, r#"by_id(Map("id" -> "b-{n}", "by" -> drawn))"#),
];

/// What is refused of a task that does this.
fn refused(body: &str) -> Vec<String> {
    let text = format!("{WORLD}\n@retry(5, on: Unreachable)\n@idempotent(n)\ntask pays(n: Int) = {{\n  {body}\n}}\n");
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    let errors = match check(loaded.unwrap_or_else(|f| panic!("{body}: {}", f.render()))) {
        Ok(_) => Vec::new(),
        Err(e) => e.errors,
    };
    assert!(errors.iter().all(|x| x.code == "E-OPEN"), "{body}: {errors:?}");
    errors.into_iter().map(|x| x.message).collect()
}

fn under(first: &str, second: &str) -> Vec<String> {
    refused(&format!(
        "let drawn = \"{{random.token()}}\"; \
         http.call(BANK, body: \"one {{n}}\", headers: keyed({first})); \
         http.call(BANK, body: \"two {{n}}\", headers: keyed({second}));"
    ))
}

#[test]
fn a_function_gives_another_key_where_that_part_of_what_it_gets_is_another() {
    for (first, second) in ANOTHER {
        let said = under(first, second);
        assert!(said.len() == 1 && said[0].contains("has another key"), "{first} {second}: {said:#?}");
    }
}

#[test]
fn a_function_gives_the_same_key_whatever_stands_beside_it() {
    for (first, second) in THE_SAME {
        assert_eq!(under(first, second), [""; 0], "{first} {second}");
    }
}

/// `"{month}"` names the month, and so does `"{month + 1}"`.
#[test]
fn a_number_out_of_a_range_names_what_it_counts_in_a_sum_too() {
    for key in ["{n}-{month}", "{n}-{month + 1}", "{n}-{2 * month - 1}"] {
        let body = format!(
            "for month in 1..=(months.get(n) else 1) {{ \
             http.call(BANK, body: \"{{n}} {{month}}\", headers: keyed(\"{key}\")); }} renewed(n);"
        );
        assert_eq!(refused(&body), [""; 0], "{key}");
    }
}

/// Whether `known` fails hangs on `seen`, the second time as the first, though what it gives is one number.
#[test]
fn a_function_may_fail_the_second_time_too() {
    let said = refused(
        "let a = known(n) else 2; let b = known(n) else http.call(BANK, body: \"x\").status; \
         http.call(BANK, body: \"y\"); mark(n);",
    );
    assert!(said.iter().any(|x| x.contains("is not done in each try")), "{said:#?}");
}

/// A function that is kept is called once or never or often, and that is no loop.
#[test]
fn a_call_in_a_function_that_is_kept_is_no_pass_of_a_loop() {
    for go in ["go(\"x\");", "if not (n in seen) { mark(n); } go(\"x\");"] {
        let said = refused(&format!("let go = b => http.call(BANK, body: b); {go} mark(n);"));
        let is_said =
            said[0].contains("how often `b => http.call(BANK, body: b)` is called does not follow from the text");
        assert!(said.len() == 1 && is_said, "{go}: {said:#?}");
    }
}
