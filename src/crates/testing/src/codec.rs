//! Values as JSON and back: a counterexample outlives the program it was found in.
//!
//! What a value is of is written by name, a type by its path and a field by its own, so a program that has changed
//! since reads the value it has a place for and refuses the rest. Nothing is guessed.

use crate::numbers::of_units;
use spec_lang_engine::{Dec, RangeValue, Value};
use spec_lang_ir::num::{Dim, DimAtom, F64, Num, Ratio, Suffix, Word};
use spec_lang_ir::*;
use spec_lang_wire::{Json, Object};
use std::rc::Rc;

/// `None` for what no parameter, state or argument holds: a function, a step, a world.
///
/// | Value | JSON |
/// |---|---|
/// | `()` `true` `7` `"a"` | `null` `true` `7` `"a"` |
/// | `90s` | `{"time": 90000000000}`, nanoseconds |
/// | `date"2026-12-23"` | `{"date": "2026-12-23"}` |
/// | `1.50` `1/3` | `{"decimal": "1.50"}`, all its digits; `{"fraction": [1, 3]}`, a decimal without a scale |
/// | `200u8` | `{"word": "u8", "value": 200}` |
/// | `19.90USD` `9.81[m/s^2]` | what its number is, with `"unit": {"USD": 1}`, `{"m": 1, "s": -2}` |
/// | `url"https://a.example/"` | `{"url": "https://a.example/"}` |
/// | `Token("t1")` | `{"token": "t1"}` |
/// | `b"a\x00"` | `{"bytes": "6100"}`, two lower-case hexadecimal digits for each |
/// | `0.1` as a `Float` | `{"float": "0.1"}`, the shortest digits that read back |
/// | list, array, tuple, set, range | `{"list": [..]}` `{"array": [..]}` `{"tuple": [..]}` `{"set": [..]}` `{"range": [lo, hi, inclusive]}` |
/// | map | `{"map": [[key, value], ..]}` |
/// | record | `{"type": "todo.model.Task", "fields": {"no": 1}}` |
/// | variant | the same with `"variant": "Held"`, its type `Option` or `Result` for the language's own |
pub(crate) fn encode(p: &Program, v: &Value) -> Option<Json> {
    let all = |xs: &mut dyn Iterator<Item = &Value>| xs.map(|x| encode(p, x)).collect::<Option<Vec<Json>>>();
    let one = |key: &str, value: Json| Some(Object::new().set(key, value).into());
    let fields = |of: &[Field], xs: &[Value]| {
        let each = of.iter().zip(xs).map(|(f, x)| Some((f.name.as_str(), encode(p, x)?)));
        each.collect::<Option<Object>>().filter(|_| of.len() == xs.len())
    };
    match v {
        Value::Unit => Some(Json::Null),
        Value::Bool(b) => Some((*b).into()),
        Value::Int(n) => Some((*n).into()),
        Value::Text(t) => Some((&**t).into()),
        Value::Id(n) => one("id", (*n).into()),
        Value::Time(n) => one("time", (*n).into()),
        Value::Date(d) => one("date", d.to_string().into()),
        Value::Float(x) => one("float", x.to_string().into()),
        Value::Url(t) => one("url", (&**t).into()),
        Value::Token(t) => one("token", (&**t).into()),
        Value::Bytes(b) => one("bytes", b.iter().map(|x| format!("{x:02x}")).collect::<String>().into()),
        Value::Word(w, n) => Some(Object::default().set("word", w.name()).set("value", *n).into()),
        Value::Dec(Dec { value, scale: None }) => {
            one("fraction", vec![Json::from(value.num()), Json::from(value.den())].into())
        }
        Value::Dec(Dec { value, scale }) => one("decimal", value.text(*scale).into()),
        Value::Qty(x, unit) => {
            let Json::Obj(number) = encode(p, x)? else { return None };
            let power = |(atom, power): (DimAtom, i32)| Some((atom.symbol()?, i128::from(power)));
            Some(number.set("unit", unit.powers().map(power).collect::<Option<Object>>()?).into())
        }
        Value::List(xs) => one("list", all(&mut xs.iter())?.into()),
        Value::Array(xs) => one("array", all(&mut xs.iter())?.into()),
        Value::Tuple(xs) => one("tuple", all(&mut xs.iter())?.into()),
        Value::Set(xs) => one("set", all(&mut xs.iter())?.into()),
        Value::Range(r) => one("range", vec![encode(p, &r.lo)?, encode(p, &r.hi)?, r.inclusive.into()].into()),
        Value::Map(m) => {
            let pair = |(k, v)| Some(Json::from(vec![encode(p, k)?, encode(p, v)?]));
            one("map", m.iter().map(pair).collect::<Option<Vec<Json>>>()?.into())
        }
        Value::Record(t, xs) => {
            let TypeDef::Record(of) = &p.ty(*t).def else { return None };
            Some(Object::new().set("type", type_name(p, *t)).set("fields", fields(of, xs)?).into())
        }
        Value::Variant(t, tag, xs) => {
            let TypeDef::Sum(of) = &p.ty(*t).def else { return None };
            let of = of.get(*tag as usize)?;
            let named = Object::new().set("type", type_name(p, *t)).set("variant", &of.name);
            Some(named.set("fields", fields(&of.fields, xs)?).into())
        }
        Value::Func(_)
        | Value::Group(_)
        | Value::Failure(_)
        | Value::Event(_)
        | Value::World(_)
        | Value::Step(_)
        | Value::Trace(_) => None,
        // What a literal with a suffix or a prefix stands for: these have no JSON yet, and no program makes one.
        Value::Regex(_) => None,
    }
}

/// `None` when the program has no such value. Whether it is of the type that is wanted is the reader's to ask.
pub(crate) fn decode(p: &Program, j: &Json) -> Option<Value> {
    let all = |j: &Json| j.as_arr()?.iter().map(|x| decode(p, x)).collect::<Option<Vec<Value>>>();
    let fields = |of: &[Field], j: &Json| {
        let written = j.as_obj()?;
        let each = of.iter().map(|f| decode(p, written.get(&f.name)?)).collect::<Option<Vec<Value>>>()?;
        (written.iter().count() == of.len()).then(|| Rc::from(each))
    };
    match j {
        Json::Null => return Some(Value::Unit),
        Json::Bool(b) => return Some(Value::Bool(*b)),
        Json::Int(n) => return Some(Value::Int(*n)),
        Json::Str(t) => return Some(Value::text(t)),
        Json::Num(_) | Json::Arr(_) | Json::Obj(_) => {}
    }
    if let Some(Json::Int(n)) = j.get("id") {
        return Some(Value::Id(*n));
    }
    if let Some(n) = j.get("time") {
        return n.as_int().map(Value::Time);
    }
    if let Some(text) = j.get("date") {
        return Date::read(text.as_str()?).ok().map(Value::Date);
    }
    if let Some(text) = j.get("url") {
        return text.as_str().filter(|t| Address::as_written(t).is_ok()).map(|t| Value::Url(t.into()));
    }
    if let Some(text) = j.get("token") {
        return text.as_str().map(|t| Value::Token(t.into()));
    }
    if let Some(digits) = j.get("bytes") {
        return of_digits(digits.as_str()?).map(|b| Value::Bytes(b.into()));
    }
    if let Some(word) = j.get("word") {
        let (word, n) = (Word::named(word.as_str()?)?, j.get("value")?.as_int()?);
        return (word.min()..=word.max()).contains(&n).then_some(Value::Word(word, n));
    }
    if let Some(number) = number(j) {
        return match j.get("unit") {
            Some(unit) => {
                let power =
                    |(symbol, n): (&str, &Json)| Some((DimAtom::named(symbol)?, i32::try_from(n.as_int()?).ok()?));
                let powers: Option<Vec<_>> = unit.as_obj()?.iter().map(power).collect();
                Some(Value::Qty(Rc::new(number), Rc::new(Dim::product(powers?).ok()?)))
            }
            None => Some(number),
        };
    }
    if let Some(xs) = j.get("list") {
        return Some(Value::list(all(xs)?));
    }
    if let Some(xs) = j.get("array") {
        return Some(Value::Array(Rc::new(all(xs)?)));
    }
    if let Some(xs) = j.get("tuple") {
        return Some(Value::Tuple(Rc::from(all(xs)?)));
    }
    if let Some(xs) = j.get("set") {
        return Some(Value::Set(Rc::new(all(xs)?.into_iter().collect())));
    }
    if let Some([lo, hi, inclusive]) = j.get("range").and_then(Json::as_arr) {
        let (lo, hi) = (decode(p, lo)?, decode(p, hi)?);
        return Some(Value::Range(Rc::new(RangeValue { lo, hi, inclusive: inclusive.as_bool()? })));
    }
    if let Some(pairs) = j.get("map") {
        let pair = |x: &Json| if let [k, v] = x.as_arr()? { Some((decode(p, k)?, decode(p, v)?)) } else { None };
        return Some(Value::Map(Rc::new(pairs.as_arr()?.iter().map(pair).collect::<Option<_>>()?)));
    }
    let t = type_named(p, j.get("type")?.as_str()?)?;
    match (&p.ty(t).def, j.get("variant")) {
        (TypeDef::Record(of), None) => Some(Value::Record(t, fields(of, j.get("fields")?)?)),
        (TypeDef::Sum(of), Some(name)) => {
            let tag = of.iter().position(|v| Some(v.name.as_str()) == name.as_str())?;
            Some(Value::Variant(t, u32::try_from(tag).ok()?, fields(&of[tag].fields, j.get("fields")?)?))
        }
        _ => None,
    }
}

/// `6100`: two lower-case hexadecimal digits for each byte.
fn of_digits(text: &str) -> Option<Vec<u8>> {
    let digit = |c: &u8| u8::try_from("0123456789abcdef".find(char::from(*c))?).ok();
    let pairs = text.as_bytes().chunks(2);
    pairs.map(|pair| if let [high, low] = pair { Some(digit(high)? << 4 | digit(low)?) } else { None }).collect()
}

fn number(j: &Json) -> Option<Value> {
    if let Some(text) = j.get("float") {
        return F64::parse(text.as_str()?).map(Value::Float);
    }
    if let Some([num, den]) = j.get("fraction").and_then(Json::as_arr) {
        return Some(Value::Dec(Dec { value: Ratio::new(num.as_int()?, den.as_int()?).ok()?, scale: None }));
    }
    let text = j.get("decimal")?.as_str()?;
    let size = text.strip_prefix('-').unwrap_or(text);
    let Num { mant, scale, suffix: Suffix::None } = Num::parse(size).ok()? else { return None };
    let digits = u32::try_from(scale).ok()?;
    let units = if size == text { mant } else { -mant };
    Some(Value::Dec(Dec { value: of_units(units, digits)?, scale: Some(digits) }))
}

fn type_name(p: &Program, t: TypeId) -> String {
    p.qualified(&p.ty(t).info)
}

fn type_named(p: &Program, name: &str) -> Option<TypeId> {
    (0u32..).zip(&p.types).find(|(_, t)| p.qualified(&t.info) == name).map(|(i, _)| TypeId(i))
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests;
