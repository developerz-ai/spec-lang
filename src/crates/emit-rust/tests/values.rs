//! The runtime's numbers, bytes and texts of values against `lir/vectors/values.tsv`, which a model in Python wrote.

#![allow(dead_code, unused_imports, clippy::unwrap_used, clippy::panic)]

#[path = "../runtime/rt/mod.rs"]
mod rt;

use rt::bytes::{self, Bytes};
use rt::exact::{self, Exact};
use rt::float::Float;
use rt::rounding::{self, Rounding};
use rt::{Int, Opt, R, Show, Why, budget, word};
use std::collections::BTreeMap;

/// A value as the file writes it.
trait Written: Sized {
    fn read(t: &str) -> Self;
    fn write(&self) -> String;
}

impl Written for Int {
    fn read(t: &str) -> Self {
        t.parse().unwrap()
    }
    fn write(&self) -> String {
        self.to_string()
    }
}

impl Written for bool {
    fn read(t: &str) -> Self {
        t.parse().unwrap()
    }
    fn write(&self) -> String {
        self.to_string()
    }
}

/// `n/d`, which nothing but the operations under test can make: `n / 1` divided by `d / 1`.
impl Written for Exact {
    fn read(t: &str) -> Self {
        let whole = |t| exact::of(Int::read(t), 0).unwrap();
        let (n, d) = t.split_once('/').unwrap();
        exact::div(whole(n), whole(d)).unwrap()
    }
    fn write(&self) -> String {
        let shown = format!("{self:?}");
        let mut parts = shown.split(|c: char| !c.is_ascii_digit() && c != '-').filter(|p| !p.is_empty());
        format!("{}/{}", parts.next().unwrap(), parts.next().unwrap())
    }
}

impl Written for Float {
    fn read(t: &str) -> Self {
        Float::new(f64::from_bits(u64::from_str_radix(t, 16).unwrap()))
    }
    fn write(&self) -> String {
        format!("{:016x}", self.get().to_bits())
    }
}

impl Written for Bytes {
    fn read(t: &str) -> Self {
        let digits = t.strip_prefix("0x").unwrap().as_bytes();
        let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
        Bytes(digits.chunks(2).map(byte).collect())
    }
    fn write(&self) -> String {
        self.0.iter().fold("0x".into(), |all, x| format!("{all}{x:02x}"))
    }
}

/// A JSON string: of the escapes, the file has `\" \\ \n \t \u00XX`.
impl Written for String {
    fn read(t: &str) -> Self {
        let mut out = String::new();
        let mut rest = t.strip_prefix('"').unwrap().strip_suffix('"').unwrap().chars();
        while let Some(c) = rest.next() {
            out.push(match (c, if c == '\\' { rest.next() } else { None }) {
                (_, None) => c,
                (_, Some('n')) => '\n',
                (_, Some('t')) => '\t',
                (_, Some('r')) => '\r',
                (_, Some('u')) => {
                    let code: String = rest.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap()
                }
                (_, Some(plain)) => plain,
            });
        }
        out
    }
    fn write(&self) -> String {
        let escape = |c: char| match c {
            '"' | '\\' => format!("\\{c}"),
            '\n' => "\\n".into(),
            '\t' => "\\t".into(),
            '\r' => "\\r".into(),
            c if u32::from(c) < 32 => format!("\\u{:04x}", u32::from(c)),
            c => c.into(),
        };
        format!("\"{}\"", self.chars().map(escape).collect::<String>())
    }
}

impl<T: Written> Written for Vec<T> {
    fn read(t: &str) -> Self {
        let items = t.strip_prefix('[').unwrap().strip_suffix(']').unwrap();
        items.split(',').filter(|x| !x.is_empty()).map(T::read).collect()
    }
    fn write(&self) -> String {
        format!("[{}]", self.iter().map(T::write).collect::<Vec<_>>().join(","))
    }
}

impl<T: Written> Written for Opt<T> {
    fn read(t: &str) -> Self {
        if t == "none" { Opt::None } else { Opt::Some(T::read(t)) }
    }
    fn write(&self) -> String {
        if let Opt::Some(x) = self { x.write() } else { "none".into() }
    }
}

fn mode(t: &str) -> Rounding {
    use Rounding::*;
    [Floor, Ceil, Trunc, Away, HalfEven, HalfAway].into_iter().find(|m| m.show() == t).unwrap()
}

fn read<T: Written>(t: &str) -> T {
    T::read(t)
}

/// `f` of two arguments of one type.
fn two<T: Written, U: Written>(a: &[&str], f: impl FnOnce(T, T) -> U) -> R<String> {
    Ok(f(read(a[0]), read(a[1])).write())
}

fn low(n: Int, bits: &str, signed: &str) -> Int {
    match (bits, signed) {
        ("8", "false") => Int::from(n as u8),
        ("16", "false") => Int::from(n as u16),
        ("32", "false") => Int::from(n as u32),
        ("64", "false") => Int::from(n as u64),
        ("8", "true") => Int::from(n as i8),
        ("16", "true") => Int::from(n as i16),
        ("32", "true") => Int::from(n as i32),
        ("64", "true") => Int::from(n as i64),
        _ => panic!("no word of {bits} bits"),
    }
}

/// What the runtime says of one line; `None` for a primitive that is Rust's own.
fn ours(name: &str, a: &[&str]) -> Option<R<String>> {
    let floats = |f: fn(Float, Float) -> Float| two(a, f);
    let width = |i: usize| a[i].parse().unwrap();
    let exacts = |f: fn(Exact, Exact) -> R<Exact>| f(read(a[0]), read(a[1])).map(|x| x.write());
    Some(match name {
        "int.div_round" => rounding::div(read(a[0]), read(a[1]), mode(a[2])).map(|n| n.write()),
        "int.wrap" => Ok(low(read(a[0]), a[1], a[2]).write()),
        "int.wrap_mul" => Ok(low(read::<Int>(a[0]).wrapping_mul(read(a[1])), a[2], a[3]).write()),
        "int.wrap_pow" => word::pow(read(a[0]), read(a[1])).map(|n| low(n, a[2], a[3]).write()),
        "int.wrap_shl" => word::shift(read(a[1]), width(2)).map(|by| low(read::<Int>(a[0]) << by, a[2], a[3]).write()),
        "int.wrap_shr" => word::shift(read(a[1]), width(2)).map(|by| (read::<Int>(a[0]) >> by).write()),
        "int.split" => rt::int::split(read(a[0]), read(a[1])).map(|parts| parts.write()),
        "exact.clamp" => rt::clamp::<Exact>(read(a[0]), read(a[1]), read(a[2])).map(|x| x.write()),
        "float.clamp" => rt::clamp::<Float>(read(a[0]), read(a[1]), read(a[2])).map(|x| x.write()),
        "float.exact" => rt::rate::exact(read(a[0])).map(|x| x.write()),
        "exact.of" => exact::of(read(a[0]), a[1].parse().unwrap()).map(|x| x.write()),
        "exact.add" => exacts(exact::add),
        "exact.sub" => exacts(exact::sub),
        "exact.mul" => exacts(exact::mul),
        "exact.div" => exacts(exact::div),
        "exact.min" => two(a, |x: Exact, y| x.min(y)),
        "exact.max" => two(a, |x: Exact, y| x.max(y)),
        "exact.lt" => two(a, |x: Exact, y| x < y),
        "exact.le" => two(a, |x: Exact, y| x <= y),
        "exact.gt" => two(a, |x: Exact, y| x > y),
        "exact.ge" => two(a, |x: Exact, y| x >= y),
        "exact.neg" => exact::neg(read(a[0])).map(|x| x.write()),
        "exact.abs" => exact::abs(read(a[0])).map(|x| x.write()),
        "exact.pow" => exact::pow(read(a[0]), read(a[1])).map(|x| x.write()),
        "exact.round" => exact::round(read(a[0]), a[1].parse().unwrap(), mode(a[2])).map(|n| n.write()),
        "exact.sum" => exact::sum(&read::<Vec<Exact>>(a[0])).map(|x| x.write()),
        "float.ratio" => two(a, Float::ratio),
        "float.add" => floats(|x, y| x + y),
        "float.sub" => floats(|x, y| x - y),
        "float.mul" => floats(|x, y| x * y),
        "float.div" => floats(|x, y| x / y),
        "float.min" => floats(Ord::min),
        "float.max" => floats(Ord::max),
        "float.lt" => two(a, |x: Float, y| x < y),
        "float.le" => two(a, |x: Float, y| x <= y),
        "float.gt" => two(a, |x: Float, y| x > y),
        "float.ge" => two(a, |x: Float, y| x >= y),
        "eq" => two(a, |x: Float, y| x == y),
        "float.neg" => Ok((-read::<Float>(a[0])).write()),
        "float.abs" => Ok(read::<Float>(a[0]).abs().write()),
        "float.sqrt" => Ok(read::<Float>(a[0]).sqrt().write()),
        "float.pow" => read::<Float>(a[0]).pow(read(a[1])).map(|x| x.write()),
        "float.round" => read::<Float>(a[0]).round(mode(a[1])).map(|n| n.write()),
        "float.sum" => Ok(Float::sum(&read::<Vec<Float>>(a[0])).write()),
        "list.sort" => Ok(rt::list::sort(&read::<Vec<Float>>(a[0]), read(a[1])).write()),
        "bytes.size" => Ok(bytes::size(&read(a[0])).write()),
        "bytes.index" => bytes::at(&read(a[0]), read(a[1])).map(|n| n.write()),
        "bytes.take" => Ok(bytes::take(&read(a[0]), read(a[1])).write()),
        "bytes.drop" => Ok(bytes::drop(&read(a[0]), read(a[1])).write()),
        "bytes.concat" => two(a, |x: Bytes, y| bytes::concat(&x, &y)),
        "bytes.text" => bytes::text(&read(a[0])).map(|t| t.write()),
        "bytes.list" => Ok(bytes::list(&read(a[0])).write()),
        "bytes.of_list" => bytes::of_list(&read::<Vec<Int>>(a[0])).map(|b| b.write()),
        "bytes.of_int" => Ok(bytes::of_int(read(a[0]), a[1].parse().unwrap(), read(a[2])).write()),
        "bytes.int" => Ok(bytes::int(&read(a[0]), read(a[1]), read(a[2])).write()),
        "bytes.lt" => two(a, |x: Bytes, y| x < y),
        "bytes.le" => two(a, |x: Bytes, y| x <= y),
        "bytes.gt" => two(a, |x: Bytes, y| x > y),
        "bytes.ge" => two(a, |x: Bytes, y| x >= y),
        "date.year" => Ok(rt::date::Date(read(a[0])).year().write()),
        "date.month" => Ok(rt::date::Date(read(a[0])).month().write()),
        "date.day" => Ok(rt::date::Date(read(a[0])).day().write()),
        "date.weekday" => Ok(rt::date::Date(read(a[0])).weekday().write()),
        "url.scheme" => Ok(rt::url::Url(read(a[0])).scheme().write()),
        "url.host" => Ok(rt::url::Url(read(a[0])).host().write()),
        "url.port" => Ok(rt::url::Url(read(a[0])).port().write()),
        "url.path" => Ok(rt::url::Url(read(a[0])).path().write()),
        "url.query" => Ok(rt::url::Url(read(a[0])).query().write()),
        "url.fragment" => Ok(rt::url::Url(read(a[0])).fragment().write()),
        "show" => Ok(shown(a[0], a[1])?.write()),
        // Rust has them for each word.
        "int.trailing_zeros" | "int.leading_zeros" | "int.count_ones" | "print" => return None,
        _ => panic!("nobody reads {name}"),
    })
}

/// `None` for a type that the printer writes: a number with a unit.
fn shown(ty: &str, v: &str) -> Option<String> {
    let n = || read::<Int>(v);
    Some(match ty {
        "Time" => rt::time::Time(n()).show(),
        "Decimal[0]" => rt::decimal::Decimal::<0>(n()).show(),
        "Decimal[2]" => rt::decimal::Decimal::<2>(n()).show(),
        "Decimal[3]" => rt::decimal::Decimal::<3>(n()).show(),
        "Decimal[38]" => rt::decimal::Decimal::<38>(n()).show(),
        "Exact" => read::<Exact>(v).show(),
        "Exact[USD]" => exact::in_currency(read(v), "USD"),
        "u8" => word::fit::<u8>(n()).unwrap().show(),
        "u16" => word::fit::<u16>(n()).unwrap().show(),
        "u32" => word::fit::<u32>(n()).unwrap().show(),
        "u64" => word::fit::<u64>(n()).unwrap().show(),
        "i8" => word::fit::<i8>(n()).unwrap().show(),
        "i16" => word::fit::<i16>(n()).unwrap().show(),
        "i32" => word::fit::<i32>(n()).unwrap().show(),
        "i64" => word::fit::<i64>(n()).unwrap().show(),
        "Id" => rt::id::Id(n()).show(),
        "Date" => rt::date::Date(n()).show(),
        "Url" => rt::url::Url(read(v)).show(),
        "Token" => rt::token::Token(read(v)).show(),
        "Bytes" => read::<Bytes>(v).show(),
        "Float" => read::<Float>(v).show(),
        _ if ty.contains('[') => return None,
        _ => panic!("no value of {ty}"),
    })
}

#[test]
fn every_vector_holds() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../lir/vectors/values.tsv");
    let lines = std::fs::read_to_string(path).unwrap();
    let mut asked: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for line in lines.lines() {
        let mut fields: Vec<&str> = line.split('\t').collect();
        let (name, want) = (fields.remove(0), fields.pop().unwrap());
        budget::refill();
        let got = match ours(name, &fields) {
            None => continue,
            Some(Ok(got)) => got,
            Some(Err(halt)) => match halt.why() {
                Why::Fail(f) => format!("fail {}", f.name),
                _ => format!("stop {}", halt.code()),
            },
        };
        *asked.entry(name).or_default() += 1;
        if got != want {
            wrong.push(format!("{line}\n    gave {got}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
    assert!(asked.values().sum::<usize>() > 2000 && asked.len() >= 54, "{asked:?}");
}

#[test]
fn a_word_holds_what_fits_and_nothing_else() {
    assert_eq!(word::fit::<u8>(255).ok(), Some(255));
    assert_eq!(word::fit::<i8>(-128).ok(), Some(-128));
    for halt in [word::fit::<u8>(256).err(), word::fit::<u8>(-1).err(), word::fit::<i64>(1 << 63).err()] {
        assert_eq!(halt.map(|h| h.code()), Some("E-CLAIM"));
    }
}

/// A text from outside is a `Url` where the compiler takes it as a literal: on every row of the URL standard's test data,
/// what is read and what comes out, and on each of these with one character more.
#[test]
fn an_address_is_read_as_the_compiler_reads_a_literal() {
    let rows = spec_lang_wire::Json::parse(include_str!("../../ir/vectors/urltestdata.json")).unwrap();
    let text = |row: &spec_lang_wire::Json, name: &str| row.get(name).and_then(|t| t.as_str()).map(str::to_string);
    let rows = rows.as_arr().into_iter().flatten().filter(|r| r.as_obj().is_some());
    let all: Vec<String> = rows.flat_map(|r| [text(r, "input"), text(r, "href")]).flatten().collect();
    let (mut asked, mut taken, mut wrong) = (0, 0, Vec::new());
    let mut ask = |text: &str| {
        let is_literal = !text.contains(['"', '\\', '{', '}']) && spec_lang_ir::Address::as_written(text).is_ok();
        asked += 1;
        taken += i32::from(is_literal);
        if rt::url::Url::read(text).is_some() != is_literal {
            wrong.push(format!("{text:?}: a literal {is_literal}"));
        }
    };
    for (i, text) in all.iter().enumerate() {
        ask(text);
        let places: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
        for (k, more) in "%'`^|@:/?#[].0xA".chars().enumerate() {
            let at = places[(i * 7 + k * 3) % places.len()];
            ask(&format!("{}{more}{}", &text[..at], &text[at..]));
        }
    }
    assert!(wrong.is_empty(), "{} of {asked}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(taken > asked / 10, "{taken} of {asked}");
}

#[test]
fn a_date_and_a_time_are_read_as_they_are_shown() {
    use rt::date::{Date, FIRST, LAST};
    use rt::time::Time;
    for day in (FIRST..=LAST).step_by(97).chain([FIRST, LAST]) {
        assert_eq!(Date::read(&Date(day).text()), Some(Date(day)));
    }
    for none in ["2026-02-29", "0000-12-31", "2026-1-01", "+026-01-01", "2026-01-01-", "2026-01-0a", ""] {
        assert_eq!(Date::read(none), None, "{none}");
    }
    for time in [0, 1, -1, 999, 1_000, 60_000_000_000, -86_400_000_000_000, Int::MAX, Int::MIN + 1] {
        assert_eq!(Time::read(&Time(time).show()), Some(Time(time)));
    }
    for none in ["90", "1.5h", "+1h", "1h30min", "h", "1H", "170141183460469231731687303715884105728ns"] {
        assert_eq!(Time::read(none), None, "{none}");
    }
}
