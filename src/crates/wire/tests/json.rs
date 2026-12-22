//! The reader against RFC 8259, and the writer against the reader.

#![allow(clippy::unwrap_used)]

use spec_lang_wire::{Json, MAX_DEPTH, Object};
use spec_lang_world::Rng;

fn int(n: i128) -> Json {
    Json::Int(n)
}

fn num(text: &str) -> Json {
    let v = Json::number(text).unwrap();
    assert!(matches!(v, Json::Num(_)), "{text} is an integer");
    v
}

/// Texts and the one value each stands for.
#[test]
fn what_is_json_is_read() {
    let table: Vec<(&str, Json)> = vec![
        ("null", Json::Null),
        (" \t\r\n true \n", true.into()),
        ("false", false.into()),
        ("0", int(0)),
        ("-7", int(-7)),
        ("170141183460469231731687303715884105727", int(i128::MAX)),
        ("-170141183460469231731687303715884105728", int(i128::MIN)),
        ("170141183460469231731687303715884105728", num("170141183460469231731687303715884105728")),
        ("-0", num("-0")),
        ("1.50", num("1.50")),
        ("-0.0e-0", num("-0.0e-0")),
        ("1E400", num("1E400")),
        ("2e+3", num("2e+3")),
        (r#""""#, "".into()),
        (r#""\"\\\/\b\f\n\r\t""#, "\"\\/\u{8}\u{c}\n\r\t".into()),
        (r#""\u00e9\u00E9\u0000""#, "éé\0".into()),
        (r#""\ud83d\ude00 \uD83D\uDE00""#, "😀 😀".into()),
        (r#""\ue000 \uffff""#, "\u{e000} \u{ffff}".into()),
        ("\"é 😀 \u{7f} \u{2028} \u{feff}\"", "é 😀 \u{7f} \u{2028} \u{feff}".into()),
        ("[]", Json::Arr(vec![])),
        ("[ ]", Json::Arr(vec![])),
        ("[1,[2],[ ],{}]", vec![int(1), vec![2].into(), Json::Arr(vec![]), Object::new().into()].into()),
        ("{}", Object::new().into()),
        (
            r#"{ "b" : 1 , "a" : { "" : [ null ] } }"#,
            Object::new().set("b", 1).set("a", Object::new().set("", vec![Json::Null])).into(),
        ),
        (r#"{"a":{"k":1},"b":{"k":1}}"#, {
            let one = Object::new().set("k", 1);
            Object::new().set("a", one.clone()).set("b", one).into()
        }),
    ];
    for (text, want) in table {
        assert_eq!(Json::parse(text), Ok(want), "{text}");
    }
}

/// Texts that are not JSON, where each stops being it, and what is said.
#[test]
fn what_is_not_json_is_refused_at_its_place() {
    const END: &str = "the end of the text";
    let table = [
        ("", 0, format!("expected a value, found {END}")),
        (" \n ", 3, format!("expected a value, found {END}")),
        ("nul", 0, "expected a value, found `n`".into()),
        ("True", 0, "expected a value, found `T`".into()),
        ("nullx", 4, format!("expected {END}, found `x`")),
        ("NaN", 0, "expected a value, found `N`".into()),
        ("-Infinity", 1, "expected a digit, found `I`".into()),
        ("'a'", 0, "expected a value, found `'`".into()),
        ("\u{feff}1", 0, "expected a value, found `\u{feff}`".into()),
        ("\u{c}1", 0, "expected a value, found U+000C".into()),
        ("1 2", 2, format!("expected {END}, found `2`")),
        ("1 // one", 2, format!("expected {END}, found `/`")),
        // Numbers.
        ("01", 1, format!("expected {END}, found `1`")),
        ("-01", 2, format!("expected {END}, found `1`")),
        ("+1", 0, "expected a value, found `+`".into()),
        (".5", 0, "expected a value, found `.`".into()),
        ("1.", 2, format!("expected a digit, found {END}")),
        ("1.e3", 2, "expected a digit, found `e`".into()),
        ("1e", 2, format!("expected a digit, found {END}")),
        ("1e+", 3, format!("expected a digit, found {END}")),
        ("-", 1, format!("expected a digit, found {END}")),
        ("0x10", 1, format!("expected {END}, found `x`")),
        // Strings.
        ("\"a", 2, format!("expected `\"`, found {END}")),
        ("\"a\nb\"", 2, "expected an escape for a control character, found U+000A".into()),
        (r#""\x""#, 2, "expected an escape: one of \" \\ / b f n r t u, found `x`".into()),
        (r#""\"#, 2, format!("expected an escape: one of \" \\ / b f n r t u, found {END}")),
        (r#""\u12g4""#, 5, "expected a hexadecimal digit, found `g`".into()),
        (r#""\u+123""#, 3, "expected a hexadecimal digit, found `+`".into()),
        (r#""\u12"#, 5, format!("expected a hexadecimal digit, found {END}")),
        (r#""é\ud83d""#, 3, "half of a surrogate pair is no character".into()),
        (r#""\ude00""#, 1, "half of a surrogate pair is no character".into()),
        (r#""\ud83d\u0041""#, 1, "half of a surrogate pair is no character".into()),
        (r#""\ud83d\ud83d\ude00""#, 1, "half of a surrogate pair is no character".into()),
        // Arrays.
        ("[", 1, format!("expected a value, found {END}")),
        ("[1", 2, format!("expected `,` or `]`, found {END}")),
        ("[1,]", 3, "expected a value, found `]`".into()),
        ("[,1]", 1, "expected a value, found `,`".into()),
        ("[1 2]", 3, "expected `,` or `]`, found `2`".into()),
        ("[1}", 2, "expected `,` or `]`, found `}`".into()),
        ("]", 0, "expected a value, found `]`".into()),
        ("[]]", 2, format!("expected {END}, found `]`")),
        // Objects.
        ("{", 1, format!("expected a key or `}}`, found {END}")),
        ("{a:1}", 1, "expected a key or `}`, found `a`".into()),
        (r#"{"a"}"#, 4, "expected `:`, found `}`".into()),
        (r#"{"a":}"#, 5, "expected a value, found `}`".into()),
        (r#"{"a":1,}"#, 7, "expected a key, found `}`".into()),
        (r#"{"a":1]"#, 6, "expected `,` or `}`, found `]`".into()),
        (r#"{"a":1,"b":2,"\u0061":3,"b":4}"#, 13, "the key \"a\" a second time in one object".into()),
    ];
    for (text, at, what) in table {
        let e = Json::parse(text).expect_err(text);
        assert_eq!((e.at, e.what), (at, what), "{text}");
    }
}

#[test]
fn an_error_names_its_line_and_column() {
    let e = Json::parse("{\n  \"é\": 1,\n  \"é\" 2\n}").unwrap_err();
    assert_eq!(e.to_string(), "line 3, column 7: expected `:`, found `2`");
}

/// The deepest text the reader takes is read, copied, compared, printed and dropped on a small stack,
/// and one level more is an error however many follow.
#[test]
fn depth_never_ends_the_stack() {
    let nested = |n: usize| format!("{}{}", "[{\"k\":".repeat(n / 2), "}]".repeat(n / 2)).replace(":}", ":1}");
    let deepest = nested(MAX_DEPTH);
    let small = std::thread::Builder::new().stack_size(1 << 20);
    let walked = small.spawn(move || {
        let v = Json::parse(&deepest).unwrap();
        assert_eq!(v.clone(), v);
        assert_eq!(v.to_string(), deepest);
        assert_eq!(Json::parse(&v.pretty()), Ok(v));
        for levels in [MAX_DEPTH + 2, 1_000_000] {
            let e = Json::parse(&nested(levels)).unwrap_err();
            assert_eq!(
                (e.at, e.what),
                (MAX_DEPTH / 2 * 6, "more than 1000 arrays and objects inside each other".into())
            );
        }
    });
    walked.unwrap().join().unwrap();
}

#[test]
fn the_two_layouts() {
    let nodes = vec![Object::new().set("id", "a\"b").set("n", 2)];
    let v = Json::from(
        Object::new()
            .set("view", "calls")
            .set("nodes", nodes)
            .set("tags", vec!["x", "y"])
            .set("none", Json::Arr(vec![]))
            .set_opt("absent", None::<&str>)
            .set_opt("deep", Some(vec![Json::Arr(vec![]), Object::new().into()])),
    );
    let line = r#"{"view":"calls","nodes":[{"id":"a\"b","n":2}],"tags":["x","y"],"none":[],"deep":[[],{}]}"#;
    assert_eq!(v.to_string(), line);
    let page = r#"{
  "view": "calls",
  "nodes": [
    {"id": "a\"b", "n": 2}
  ],
  "tags": ["x", "y"],
  "none": [],
  "deep": [
    [],
    {}
  ]
}
"#;
    assert_eq!(v.pretty(), page);
    assert_eq!(Json::from("\"\\\n\r\t\u{1}\u{7f}é").to_string(), "\"\\\"\\\\\\n\\r\\t\\u0001\u{7f}é\"");
}

#[test]
fn a_key_set_twice_keeps_its_place_and_its_last_value() {
    let o = Object::new().set("a", 1).set("b", 2).set("a", 3);
    assert_eq!(Json::from(o).to_string(), r#"{"a":3,"b":2}"#);
}

#[test]
fn only_a_number_is_a_number() {
    assert_eq!(Json::number("12"), Some(int(12)));
    for text in ["", "x", "1 ", " 1", "1.", "01", "1,2"] {
        assert_eq!(Json::number(text), None, "{text}");
    }
}

/// Any value comes back from either layout, and printing what came back gives the same bytes.
#[test]
fn what_is_printed_is_read_back() {
    for seed in 0..5_000 {
        let v = random(&mut Rng::new(seed), 4);
        for text in [v.to_string(), v.pretty()] {
            assert_eq!(Json::parse(&text).as_ref(), Ok(&v), "seed {seed}: {text}");
        }
    }
}

fn random(rng: &mut Rng, depth: u64) -> Json {
    let below = |rng: &mut Rng, n: u64| rng.below(n) as usize;
    match rng.below(if depth == 0 { 5 } else { 8 }) {
        0 => Json::Null,
        1 => rng.chance(1, 2).into(),
        2 => {
            let bits = 1 << rng.below(7);
            Json::Int(rng.between(-(1 << bits), 1 << bits))
        }
        3 => {
            let digits =
                |rng: &mut Rng, n: u64| (0..=below(rng, n)).map(|_| rng.below(10).to_string()).collect::<String>();
            let (whole, fraction, exponent) = (rng.below(1000), digits(rng, 40), digits(rng, 3));
            let sign = rng.pick(&["", "-"]).unwrap();
            num(&match rng.below(3) {
                0 => format!("{sign}{whole}.{fraction}"),
                1 => format!("{sign}{whole}e-{exponent}"),
                _ => format!("{sign}{whole}.{fraction}E+{exponent}"),
            })
        }
        4 | 5 => random_text(rng).into(),
        6 => (0..below(rng, 5)).map(|_| random(rng, depth - 1)).collect(),
        _ => (0..below(rng, 5)).fold(Object::new(), |o, _| o.set(random_text(rng), random(rng, depth - 1))).into(),
    }
}

/// Mostly what needs an escape or is not ASCII.
fn random_text(rng: &mut Rng) -> String {
    let odd = ['"', '\\', '/', '\u{0}', '\u{1f}', '\u{7f}', '\n', 'u', 'é', '\u{d7ff}', '\u{e000}', '\u{ffff}', '😀'];
    (0..rng.below(8))
        .map(|_| match rng.below(3) {
            0 => char::from_u32(u32::try_from(rng.below(0x11_0000)).unwrap()).unwrap_or('\u{fffd}'),
            _ => *rng.pick(&odd).unwrap(),
        })
        .collect()
}

#[test]
fn no_value_is_null_and_an_absent_member_is_left_out() {
    let (some, none): (Option<&str>, Option<&str>) = (Some("x"), None);
    let o = Object::new().set("a", some).set("b", none).set_opt("c", some).set_opt("d", none);
    assert_eq!(o.to_string(), r#"{"a":"x","b":null,"c":"x"}"#);
}

#[test]
fn members_and_items_are_collected_in_order() {
    let o: Object = [("b", 1), ("a", 2), ("b", 3)].into_iter().collect();
    assert_eq!(o.to_string(), r#"{"b":3,"a":2}"#);
    let kept = vec!["x".to_string(), "y".to_string()];
    assert_eq!(
        Object::new().set("kept", &kept).set("n", vec![1, 2]).pretty(),
        "{\n  \"kept\": [\"x\", \"y\"],\n  \"n\": [1, 2]\n}\n"
    );
}
