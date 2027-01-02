//! Smaller values to try after a failure: the first that still fails wins,
//! and shrinking repeats from it.

use spec_lang_diag::Diag;
use spec_lang_engine::{Dec, Value};
use spec_lang_ir::num::{F64, Ratio, Rounding};
use spec_lang_ir::url::Path;
use spec_lang_ir::{Address, Date};
use spec_lang_world::draw::UNITS;
use spec_lang_world::{Automaton, List};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::rc::Rc;

/// How many items of an array are made smaller one by one.
const SHRUNK_ITEMS: usize = 64;

/// Whether a smaller case fails as the one before it. One that comes to a limit does where that is the same limit, at the
/// same place: any other is the end of another run.
pub(crate) fn fails_alike(before: &Diag, smaller: &Diag) -> bool {
    let at_limit = |d: &Diag| d.limit.map(|limit| (limit, d.span));
    before.code == smaller.code && at_limit(before) == at_limit(smaller)
}

/// Candidates smaller than `v`, smallest first. The caller keeps only those
/// that still meet the type. `tables`: of the texts that the types of the program leave.
pub(crate) fn candidates(v: &Value, tables: &[Automaton]) -> Vec<Value> {
    let candidates = |v: &Value| candidates(v, tables);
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
            c.extend(tables.iter().flat_map(|table| of_pattern(&chars, table)));
            c.into_iter().map(|s| Value::text(&s)).collect()
        }
        Value::List(xs) => (0..xs.len())
            .map(|i| {
                let mut ys = xs.clone();
                ys.remove(i);
                Value::List(ys)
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
                    let mut fs = fields.clone();
                    Rc::make_mut(&mut fs)[i] = s;
                    c.push(Value::Variant(*t, *tag, fs));
                }
            }
            c
        }
        Value::Array(xs) => {
            // All of them as small as the first can be, then one after the other.
            let small = |x: &Value| candidates(x).into_iter().next();
            let all = || Some(xs.iter().map(|x| small(x).unwrap_or_else(|| x.clone())).collect::<List<_>>());
            let mut c: Vec<Value> = all().filter(|all| all != xs).map(Value::Array).into_iter().collect();
            for (i, x) in xs.iter().enumerate().take(SHRUNK_ITEMS) {
                for s in candidates(x) {
                    let mut items = xs.clone();
                    if let Some(x) = items.get_mut(i) {
                        *x = s;
                    }
                    c.push(Value::Array(items));
                }
            }
            c
        }
        Value::Record(t, fields) => {
            let mut c = Vec::new();
            for (i, f) in fields.iter().enumerate() {
                for s in candidates(f) {
                    let mut fs = fields.clone();
                    Rc::make_mut(&mut fs)[i] = s;
                    c.push(Value::Record(*t, fs));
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

/// Smaller texts that the pattern takes too: what stands between two places where it is in the same state goes, the most
/// at once first, and what stays gets plainer. None of a text it does not take. Of the places, those next to each other
/// and those farthest apart: every two would be too many for a long text.
fn of_pattern(chars: &[char], pattern: &Automaton) -> Vec<String> {
    let Some(states) = pattern.states(chars) else { return Vec::new() };
    let mut cuts = BTreeSet::new();
    let places = 0..states.len();
    for from in places.clone() {
        let mut like = places.clone().filter(|at| states[*at] == states[from]);
        let (first, last) = (like.next().unwrap_or(from), like.next_back().unwrap_or(from));
        let next = places.clone().skip(from + 1).find(|at| states[*at] == states[from]).unwrap_or(from);
        cuts.extend([(first, from), (from, next), (from, last)]);
    }
    let mut cuts: Vec<(usize, usize)> = cuts.into_iter().filter(|(from, to)| from < to).collect();
    cuts.sort_by_key(|(from, to)| Reverse(to - from));
    let without = |(from, to): (usize, usize)| chars[..from].iter().chain(&chars[to..]).collect();
    let mut out: Vec<String> = cuts.into_iter().map(without).collect();
    let plain: Vec<char> = chars.iter().map(|c| plainest(*c, pattern)).collect();
    if plain != chars {
        out.push(plain.iter().collect());
        for (i, c) in plain.iter().enumerate().filter(|(i, c)| **c != chars[*i]) {
            let mut one = chars.to_vec();
            one[i] = *c;
            out.push(one.iter().collect());
        }
    }
    // `aaa` without its first `a` is `aaa` without its last.
    let mut seen = BTreeSet::new();
    out.retain(|t| seen.insert(t.clone()));
    out
}

/// `c`, or a letter or a digit before it that the pattern takes for the same.
fn plainest(c: char, pattern: &Automaton) -> char {
    let class = pattern.class(c);
    ['a', 'A', '0', '1'].into_iter().take_while(|x| *x != c).find(|x| pattern.class(*x) == class).unwrap_or(c)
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
    // The least of all has no opposite.
    c.extend(n.checked_neg().filter(|_| n < 0));
    let size = i128::unsigned_abs;
    c.into_iter().filter(|x| size(*x) < size(n) || (size(*x) == size(n) && *x > n)).collect()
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
    fn the_least_int_gets_nearer_to_zero() {
        assert_eq!(ints(i128::MIN), [0, 1, i128::MIN / 2, i128::MIN + 1]);
        assert_eq!(ints(i128::MIN + 1), [0, 1, i128::MIN / 2 + 1, i128::MIN + 2, i128::MAX]);
        assert_eq!(ints(-9), [0, 1, -4, -8, 9]);
    }

    #[test]
    fn an_address_loses_what_stands_behind_its_host_first() {
        let less = |t: &str| {
            let of = |v: &Value| if let Value::Url(t) = v { t.to_string() } else { String::new() };
            candidates(&Value::Url(t.into()), &[]).iter().map(of).collect::<Vec<_>>()
        };
        assert_eq!(
            less("postgres://ada:pw@b.example:81/x?y#z"),
            [
                "https://a.example/",
                "postgres://ada:pw@b.example:81/x?y",
                "postgres://ada:pw@b.example:81/x",
                "postgres://ada:pw@b.example:81/?y#z",
                "postgres://ada:pw@b.example/x?y#z",
                "postgres://b.example:81/x?y#z",
            ]
        );
        assert_eq!(less("https://a.example/"), Vec::<String>::new());
        assert_eq!(less("http://[::1]/"), Vec::<String>::new());
    }

    #[test]
    fn a_text_of_a_pattern_gets_smaller_without_leaving_it() {
        let less = |t: &str, pattern: &str| {
            let table = Automaton::compile(pattern).unwrap();
            let all = of_pattern(&t.chars().collect::<Vec<_>>(), &table);
            assert!(all.iter().all(|t| table.matches(t)), "{all:?}");
            all
        };
        assert_eq!(less("ababab", "(ab)+"), ["ab", "abab"]);
        let any = ["", "b", "a", "-b", "a7", "7-b", "a-b", "a7b", "a7-", "aaaa", "aa-b", "a7ab", "a7-a"];
        assert_eq!(less("a7-b", "[a-z0-9-]*"), any);
        assert!(less(&"a7".repeat(500), "[a-z0-9]*").len() < 4000);
        assert_eq!(less("2026-07", r"\d{4}-\d{2}"), ["0000-00", "0026-07", "2006-07", "2020-07", "2026-00",]);
        assert_eq!(less("a@a", "[^@ ]+@[^@ ]+"), Vec::<String>::new());
        assert_eq!(less("no", r"\d+"), Vec::<String>::new());
    }
}
