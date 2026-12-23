//! Smaller values to try after a failure: the first that still fails wins,
//! and shrinking repeats from it.

use spec_lang_engine::{Dec, Value};
use spec_lang_ir::num::{F64, Ratio, Rounding};
use spec_lang_ir::url::Path;
use spec_lang_ir::{Address, Date};
use spec_lang_world::draw::UNITS;
use std::rc::Rc;

/// How many items of an array are made smaller one by one.
const SHRUNK_ITEMS: usize = 64;

/// Candidates smaller than `v`, smallest first. The caller keeps only those
/// that still meet the type.
pub fn candidates(v: &Value) -> Vec<Value> {
    match v {
        // As it plays no part: what it is where it does, stays.
        Value::Bool(true) => vec![Value::Bool(false)],
        Value::Int(n) => ints(*n).into_iter().map(Value::Int).collect(),
        Value::Word(w, n) => {
            let w = *w;
            ints(*n).into_iter().filter(|x| *x <= w.max()).map(|x| Value::Word(w, x)).collect()
        }
        Value::Time(n) => times(*n).into_iter().map(Value::Time).collect(),
        Value::Url(t) => urls(t).iter().map(|t| Value::Url(t.as_str().into())).collect(),
        Value::Date(d) => dates(*d).into_iter().map(Value::Date).collect(),
        Value::Dec(x) => {
            decimals(x.value, x.scale).into_iter().map(|value| Value::Dec(Dec { value, scale: x.scale })).collect()
        }
        Value::Float(x) => floats(x.get()).into_iter().map(|x| Value::Float(F64::new(x))).collect(),
        Value::Qty(x, unit) => candidates(x).into_iter().map(|x| Value::Qty(Rc::new(x), unit.clone())).collect(),
        Value::Text(t) => {
            let chars: Vec<char> = t.chars().collect();
            let mut c = Vec::new();
            if !chars.is_empty() {
                c.push(String::new());
                c.push(chars[..chars.len() / 2].iter().collect());
                c.push(chars[..chars.len() - 1].iter().collect());
                c.push(chars[1..].iter().collect());
            }
            c.into_iter().map(|s| Value::text(&s)).collect()
        }
        Value::List(xs) => (0..xs.len())
            .map(|i| {
                let mut ys = (**xs).clone();
                ys.remove(i);
                Value::list(ys)
            })
            .collect(),
        Value::Set(xs) => xs
            .iter()
            .map(|x| {
                let mut ys = (**xs).clone();
                ys.remove(x);
                Value::Set(Rc::new(ys))
            })
            .collect(),
        Value::Map(m) => {
            let mut c: Vec<Value> = m
                .keys()
                .map(|k| {
                    let mut n = (**m).clone();
                    n.remove(k);
                    Value::Map(Rc::new(n))
                })
                .collect();
            for (k, v) in m.iter() {
                for s in candidates(v) {
                    let mut n = (**m).clone();
                    n.insert(k.clone(), s);
                    c.push(Value::Map(Rc::new(n)));
                }
            }
            c
        }
        Value::Variant(t, tag, fields) => {
            let mut c = Vec::new();
            for (i, f) in fields.iter().enumerate() {
                for s in candidates(f) {
                    let mut fs = (**fields).clone();
                    fs[i] = s;
                    c.push(Value::Variant(*t, *tag, Rc::new(fs)));
                }
            }
            c
        }
        Value::Array(xs) => {
            // All of them as small as the first can be, then one after the other.
            let small = |x: &Value| candidates(x).into_iter().next();
            let all = || Some(xs.iter().map(|x| small(x).unwrap_or_else(|| x.clone())).collect::<Vec<_>>());
            let mut c: Vec<Value> =
                all().filter(|all| *all != **xs).map(|all| Value::Array(Rc::new(all))).into_iter().collect();
            for (i, x) in xs.iter().enumerate().take(SHRUNK_ITEMS) {
                for s in candidates(x) {
                    let mut items = (**xs).clone();
                    items[i] = s;
                    c.push(Value::Array(Rc::new(items)));
                }
            }
            c
        }
        Value::Record(t, fields) => {
            let mut c = Vec::new();
            for (i, f) in fields.iter().enumerate() {
                for s in candidates(f) {
                    let mut fs = (**fields).clone();
                    fs[i] = s;
                    c.push(Value::Record(*t, Rc::new(fs)));
                }
            }
            c
        }
        // As small as they get, or not shrunk.
        Value::Unit
        | Value::Bool(false)
        | Value::Id(_)
        | Value::Token(_)
        | Value::Bytes(_)
        | Value::Regex(_)
        | Value::Tuple(_)
        | Value::Group(_)
        | Value::Range(_)
        | Value::Func(_)
        | Value::Failure(_)
        | Value::Event(_)
        | Value::World(_)
        | Value::Step(_)
        | Value::Trace(_) => Vec::new(),
    }
}

/// The same address with less behind its host, and one that nobody chose.
fn urls(t: &str) -> Vec<String> {
    let plain = "https://a.example/".to_string();
    let Ok(url) = Address::read(t) else { return Vec::new() };
    let less = [
        Address { fragment: None, ..url.clone() },
        Address { query: None, fragment: None, ..url.clone() },
        Address { path: Path::Segments(vec![String::new()]), ..url.clone() },
        Address { port: None, ..url.clone() },
        Address { user: String::new(), password: String::new(), ..url },
    ];
    let shorter = less.iter().map(Address::to_string).filter(|x| x.len() < t.len());
    std::iter::once(plain).filter(|x| x.len() < t.len()).chain(shorter).collect()
}

/// Days nearer to 2000-01-01, a day that says of itself that nobody chose it.
fn dates(d: Date) -> Vec<Date> {
    let plain = Date::of(2000, 1, 1).map_or(0, Date::days);
    ints(d.days() - plain).into_iter().filter_map(|n| Date::from_days(plain + n)).collect()
}

/// Whole numbers nearer to zero than `n`, and `n` without its sign.
fn ints(n: i128) -> Vec<i128> {
    let mut c = vec![0, 1, n / 2, n - n.signum()];
    if n < 0 {
        c.push(-n);
    }
    c.into_iter().filter(|x| x.abs() < n.abs() || (x.abs() == n.abs() && *x > n)).collect()
}

/// Decimals nearer to zero than `x` that read better: 0, 1, `x` without its digits after the point, half of that, one
/// less; and, of what has a sign, the same without it.
fn decimals(x: Ratio, scale: Option<u32>) -> Vec<Ratio> {
    let size = |x: Ratio| if x < Ratio::ZERO { Ratio::ZERO.sub(x).ok() } else { Some(x) };
    let whole = x.round(0, Rounding::Trunc).unwrap_or(0);
    let mut tries = [0, 1, whole, whole / 2, whole - whole.signum()].map(Ratio::from).to_vec();
    // One digit less, down to the last but one.
    let digits = scale.unwrap_or(3);
    tries.extend((1..digits).filter_map(|n| x.rounded(n, Rounding::Trunc).ok()));
    let mut out: Vec<Ratio> = Vec::new();
    for y in tries.into_iter().chain(size(x)) {
        let smaller = size(y) < size(x) || size(y) == size(x) && y > x;
        if smaller && !out.contains(&y) {
            out.push(y);
        }
    }
    out
}

/// The same of floats; one that is not finite is as small as it gets.
fn floats(x: f64) -> Vec<f64> {
    if !x.is_finite() {
        return Vec::new();
    }
    let whole = x.trunc();
    let tries = [0.0, 1.0, whole, (whole / 2.0).trunc(), whole - whole.signum(), (x * 10.0).trunc() / 10.0, x.abs()];
    let mut out: Vec<f64> = Vec::new();
    for y in tries {
        let smaller = y.abs() < x.abs() || y.abs() == x.abs() && y > x;
        if smaller && !out.contains(&y) {
            out.push(y);
        }
    }
    out
}

/// Shorter lengths of time than `n` nanoseconds that read better: none, `n` cut to a whole number of each unit, half of
/// it and one unit less.
fn times(n: i128) -> Vec<i128> {
    let whole = UNITS.iter().rev().map(|unit| n - n % unit);
    let unit = UNITS.iter().rev().find(|unit| n % **unit == 0).copied().unwrap_or(1);
    let fewer = [n / unit / 2 * unit, n - n.signum() * unit];
    let mut out: Vec<i128> = Vec::new();
    for x in [0].into_iter().chain(whole).chain(fewer) {
        if x.unsigned_abs() < n.unsigned_abs() && !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_loses_what_stands_behind_its_host_first() {
        let smaller = |t: &str| {
            let of = |v: &Value| if let Value::Url(t) = v { t.to_string() } else { String::new() };
            candidates(&Value::Url(t.into())).iter().map(of).collect::<Vec<_>>()
        };
        assert_eq!(
            smaller("postgres://ada:pw@b.example:81/x?y#z"),
            [
                "https://a.example/",
                "postgres://ada:pw@b.example:81/x?y",
                "postgres://ada:pw@b.example:81/x",
                "postgres://ada:pw@b.example:81/?y#z",
                "postgres://ada:pw@b.example/x?y#z",
                "postgres://b.example:81/x?y#z",
            ]
        );
        assert_eq!(smaller("https://a.example/"), Vec::<String>::new());
        assert_eq!(smaller("http://[::1]/"), Vec::<String>::new());
    }
}
