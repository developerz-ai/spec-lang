//! Values as the store of a printed app has them, and back: the table of `libs/cli/real/README.md`, The store, read off
//! the declared type. An app writes its log with the same words.

use spec_lang_engine::Value;
use spec_lang_engine::display::show_ty;
use spec_lang_ir::{Field, NONE_TAG, Program, SOME_TAG, Ty, TyArg, TypeDef, TypeId};
use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The largest number either way that a store holds.
const MOST: i128 = 1 << 53;

/// The type that a value of `ty` is stored as: under aliases, claims and sizes.
fn base(p: &Program, ty: &Ty) -> Ty {
    match ty {
        Ty::Named(t, args) => match &p.ty(*t).def {
            TypeDef::Alias(of) => base(p, &of.subst(args)),
            TypeDef::Record(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => ty.clone(),
        },
        Ty::Where(of, _) | Ty::Len(of, ..) => base(p, of),
        Ty::Range(of) => base(p, &of.base),
        _ => ty.clone(),
    }
}

/// Whether `null` is a value of it, so that a `Some` has to say that it is one.
fn is_nullable(p: &Program, ty: &Ty) -> bool {
    matches!(base(p, ty), Ty::Option(_) | Ty::Unit)
}

/// The record that the values of a map are, when its first field is declared of the type of the key.
fn keyed(p: &Program, key: &Ty, value: &Ty) -> bool {
    let Ty::Named(t, args) = base(p, value) else { return false };
    let TypeDef::Record(fields) = &p.ty(t).def else { return false };
    fields.first().is_some_and(|f| *f.ty.subst(&args) == *key)
}

fn option(p: &Program, some: Option<Value>) -> Value {
    let tag = if some.is_some() { SOME_TAG } else { NONE_TAG };
    Value::Variant(p.option_type, tag, Rc::new(some.into_iter().collect()))
}

/// The value that `json` is of the type `ty`, or what is wrong with it.
pub(super) fn decode(p: &Program, ty: &Ty, json: &Json) -> Result<Value, String> {
    let not = |what: &str| format!("`{json}` is not {what}");
    let items = || json.as_arr().ok_or_else(|| not("a list"));
    Ok(match base(p, ty) {
        Ty::Unit if *json == Json::Null => Value::Unit,
        Ty::Unit => return Err(not("null")),
        Ty::Bool => Value::Bool(json.as_bool().ok_or_else(|| not("true or false"))?),
        Ty::Int => Value::Int(json.as_int().ok_or_else(|| not("a whole number"))?),
        Ty::Text => Value::text(json.as_str().ok_or_else(|| not("a text"))?),
        Ty::Time => Value::Time(json.as_str().and_then(|t| t.parse().ok()).ok_or_else(|| not("a time in digits"))?),
        Ty::Option(of) => match json {
            Json::Null => option(p, None),
            _ if is_nullable(p, &of) => {
                let some = json.get("some").ok_or_else(|| not("null or {\"some\": ..}"))?;
                option(p, Some(decode(p, &of, some)?))
            }
            _ => option(p, Some(decode(p, &of, json)?)),
        },
        Ty::List(of) => Value::List(Rc::new(items()?.iter().map(|x| decode(p, &of, x)).collect::<Result<_, _>>()?)),
        Ty::Set(of) => {
            let all: BTreeSet<Value> = items()?.iter().map(|x| decode(p, &of, x)).collect::<Result<_, _>>()?;
            Value::Set(Rc::new(all))
        }
        Ty::Tuple(of) => {
            let items = items()?;
            if items.len() != of.len() {
                return Err(not("a tuple of this size"));
            }
            Value::Tuple(Rc::new(of.iter().zip(items).map(|(ty, x)| decode(p, ty, x)).collect::<Result<_, _>>()?))
        }
        Ty::Map(k, v) => {
            let is_keyed = keyed(p, &k, &v);
            let entry = |x: &Json| match (x, x.as_arr()) {
                (Json::Obj(_), _) if is_keyed => {
                    let value = decode(p, &v, x)?;
                    let key = if let Value::Record(_, fields) = &value { fields.first().cloned() } else { None };
                    Ok((key.ok_or_else(|| not("a record"))?, value))
                }
                (_, Some([key, value])) => Ok((decode(p, &k, key)?, decode(p, &v, value)?)),
                _ => Err(not("a list of entries")),
            };
            Value::Map(Rc::new(items()?.iter().map(entry).collect::<Result<BTreeMap<_, _>, String>>()?))
        }
        Ty::Named(t, args) => named(p, t, &args, json)?,
        _ => return Err(format!("no store holds a `{}`", show_ty(p, ty))),
    })
}

/// A record or a variant.
fn named(p: &Program, t: TypeId, args: &[TyArg], json: &Json) -> Result<Value, String> {
    let of = |fields: &[Field], given: &Object| {
        if let Some((extra, _)) = given.iter().find(|(key, _)| !fields.iter().any(|f| f.name == *key)) {
            return Err(format!("`{}` has no `{extra}`", p.ty(t).info.name));
        }
        let field = |f: &Field| {
            let value = given.get(&f.name).ok_or_else(|| format!("no `{}` in `{json}`", f.name))?;
            decode(p, &f.ty.subst(args), value)
        };
        fields.iter().map(field).collect::<Result<Vec<_>, _>>().map(Rc::new)
    };
    let name = &p.ty(t).info.name;
    let not = || format!("`{json}` is no `{name}`");
    match &p.ty(t).def {
        TypeDef::Record(fields) => Ok(Value::Record(t, of(fields, json.as_obj().ok_or_else(not)?)?)),
        TypeDef::Sum(variants) => {
            let none = Object::new();
            let (called, given) = match json {
                Json::Str(called) => (called.as_str(), &none),
                Json::Obj(one) => match one.iter().collect::<Vec<_>>()[..] {
                    [(called, given)] => (called, given.as_obj().ok_or_else(not)?),
                    _ => return Err(not()),
                },
                _ => return Err(not()),
            };
            let (tag, variant) = (0u32..).zip(variants).find(|(_, v)| v.name == called).ok_or_else(not)?;
            Ok(Value::Variant(t, tag, of(&variant.fields, given)?))
        }
        TypeDef::Alias(_) | TypeDef::Rules(_) => Err(not()),
    }
}

/// An entry of a list, a set or a map: where it stands, which is its key in a map, itself in a set, and `None` in a list,
/// and its value.
pub(super) type Entry<'v> = (Option<&'v Value>, &'v Value);

/// What stands between the brackets of a list, a set or a map.
pub(super) struct Entries<'v> {
    /// The type of the keys of a map, where they are written.
    key: Option<Ty>,
    value: Ty,
    pub all: Vec<Entry<'v>>,
}

impl<'v> Entries<'v> {
    /// `None` for a value that is written without brackets.
    pub fn of(p: &Program, ty: &Ty, v: &'v Value) -> Option<Entries<'v>> {
        Some(match (base(p, ty), v) {
            (Ty::List(of), Value::List(xs)) => {
                Entries { key: None, value: *of, all: xs.iter().map(|x| (None, x)).collect() }
            }
            (Ty::Set(of), Value::Set(xs)) => {
                Entries { key: None, value: *of, all: xs.iter().map(|x| (Some(x), x)).collect() }
            }
            (Ty::Map(k, of), Value::Map(m)) => {
                let own = |(k, v): (&Value, &Value)| matches!(v, Value::Record(_, xs) if xs.first() == Some(k));
                let is_own = keyed(p, &k, &of) && m.iter().all(own);
                Entries { key: (!is_own).then_some(*k), value: *of, all: m.iter().map(|(k, v)| (Some(k), v)).collect() }
            }
            _ => return None,
        })
    }

    pub fn has_keys(&self) -> bool {
        self.key.is_some()
    }

    /// One of them as the store writes it.
    pub fn write(&self, p: &Program, (at, v): Entry) -> Option<String> {
        let v = encode(p, &self.value, v)?;
        match &self.key {
            Some(ty) => Some(format!("[{},{v}]", encode(p, ty, at?)?)),
            None => Some(v),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many values this thread has written.
    pub(super) static ENCODED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `v` as the store writes it; `None` for what it does not hold. Equal values are written alike: `kept` goes by that.
pub(super) fn encode(p: &Program, ty: &Ty, v: &Value) -> Option<String> {
    #[cfg(test)]
    ENCODED.set(ENCODED.get() + 1);
    let list = |all: &mut dyn Iterator<Item = Option<String>>| {
        all.collect::<Option<Vec<_>>>().map(|all| format!("[{}]", all.join(",")))
    };
    if let Some(entries) = Entries::of(p, ty, v) {
        return list(&mut entries.all.iter().map(|x| entries.write(p, *x)));
    }
    let fields = |of: &[Field], args: &[TyArg], xs: &[Value]| {
        let one = |(f, x): (&Field, &Value)| Some(format!("{}:{}", quote(&f.name), encode(p, &f.ty.subst(args), x)?));
        of.iter().zip(xs).map(one).collect::<Option<Vec<_>>>().map(|all| format!("{{{}}}", all.join(",")))
    };
    match (base(p, ty), v) {
        (Ty::Unit, Value::Unit) => Some("null".into()),
        (Ty::Bool, Value::Bool(b)) => Some(b.to_string()),
        (Ty::Int, Value::Int(n)) => (-MOST..=MOST).contains(n).then(|| n.to_string()),
        (Ty::Text, Value::Text(t)) => Some(quote(t)),
        (Ty::Time, Value::Time(n)) => Some(quote(&n.to_string())),
        (Ty::Option(_), Value::Variant(_, NONE_TAG, _)) => Some("null".into()),
        (Ty::Option(of), Value::Variant(_, _, some)) => {
            let x = encode(p, &of, some.first()?)?;
            Some(if is_nullable(p, &of) { format!("{{\"some\":{x}}}") } else { x })
        }
        (Ty::Tuple(of), Value::Tuple(xs)) => list(&mut of.iter().zip(xs.iter()).map(|(ty, x)| encode(p, ty, x))),
        (Ty::Named(t, args), Value::Record(_, xs)) => match &p.ty(t).def {
            TypeDef::Record(of) => fields(of, &args, xs),
            _ => None,
        },
        (Ty::Named(t, args), Value::Variant(_, tag, xs)) => match &p.ty(t).def {
            TypeDef::Sum(of) => {
                let of = of.get(*tag as usize)?;
                if of.fields.is_empty() {
                    return Some(quote(&of.name));
                }
                Some(format!("{{{}:{}}}", quote(&of.name), fields(&of.fields, &args, xs)?))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Only what JSON has to have escaped is.
pub(super) fn quote(text: &str) -> String {
    let one = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        c if u32::from(c) < 0x20 => format!("\\u{:04x}", u32::from(c)),
        c => c.to_string(),
    };
    format!("\"{}\"", text.chars().map(one).collect::<String>())
}
