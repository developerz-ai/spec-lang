//! A type as a JSON Schema of what a library's runtime writes for a value of it (`libs/cli/real/README.md`, The store). An app
//! that answers whoever asks from outside hands them on; a record and a sum has one of its own, under its name, as
//! OpenAPI keeps them.

use spec_lang_ir::{TypeId, dim_text};
use spec_lang_lir::{DTy, Lir, TypeDef, Variant};
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;

/// Where the schemas with a name are.
const NAMED: &str = "#/components/schemas/";

pub(crate) struct Schemas<'a> {
    lir: &'a Lir,
    names: BTreeMap<TypeId, String>,
    /// In the order in which they were met.
    named: Vec<(String, Json)>,
}

fn schema(kind: &str) -> Object {
    Object::new().set("type", kind)
}

impl<'a> Schemas<'a> {
    pub fn new(lir: &'a Lir) -> Self {
        Schemas { lir, names: BTreeMap::new(), named: Vec::new() }
    }

    /// One object of all that have a name.
    pub fn all(self) -> Json {
        self.named.into_iter().fold(Object::new(), |all, (name, of)| all.set(name, of)).into()
    }

    pub fn of(&mut self, d: &DTy) -> Json {
        self.with(d, Vec::new()).into()
    }

    /// `claims`: what has to hold of `self` besides.
    fn with(&mut self, d: &DTy, mut claims: Vec<String>) -> Object {
        let lir = self.lir;
        let of = match d {
            DTy::Where(base, claim) => {
                claims.insert(0, lir.claim(*claim).text.clone());
                return self.with(base, claims);
            }
            DTy::Len { of, lo, hi } => {
                let is_text = matches!(base(lir, of), DTy::Text);
                let (least, most) = if is_text { ("minLength", "maxLength") } else { ("minItems", "maxItems") };
                return self.with(of, claims).set(least, i128::from(*lo)).set(most, i128::from(*hi));
            }
            DTy::Named(t) => match &lir.ty(*t).def {
                TypeDef::Alias { of } => return self.with(of, claims),
                _ => Object::new().set("$ref", format!("{NAMED}{}", self.name(*t))),
            },
            DTy::Range { lo, hi, inclusive } => {
                let most = if *inclusive { *hi } else { hi.saturating_sub(1) };
                schema("integer").set("minimum", *lo).set("maximum", most)
            }
            DTy::Int | DTy::Id(_) => schema("integer"),
            DTy::Word(w) => {
                claims.insert(0, w.name().to_string());
                schema("integer")
            }
            DTy::Bool => schema("boolean"),
            DTy::Unit => schema("null"),
            DTy::Time => {
                claims.insert(0, "a time in nanoseconds".into());
                schema("string").set("pattern", "^-?[0-9]+$")
            }
            DTy::Date => schema("string").set("format", "date"),
            DTy::Url => schema("string").set("format", "uri"),
            DTy::Decimal { scale, .. } => schema("string").set("pattern", format!("{}$", digits(*scale))),
            DTy::Qty(of, unit) => {
                let scale = if let DTy::Decimal { scale, .. } = &**of { *scale } else { 0 };
                schema("string").set("pattern", format!("{}{}$", digits(scale), dim_text(unit)))
            }
            DTy::Option(x) => {
                let some = self.of(x);
                let some = if is_nullable(lir, x) {
                    let some = Object::new().set("some", some);
                    schema("object").set("properties", some).set("required", vec![Json::from("some")]).into()
                } else {
                    some
                };
                Object::new().set("anyOf", vec![some, schema("null").into()])
            }
            DTy::List(x) => schema("array").set("items", self.of(x)),
            DTy::Set(x) => schema("array").set("items", self.of(x)).set("uniqueItems", true),
            DTy::Tuple(xs) => self.tuple(xs.iter()),
            DTy::Map(k, v) => {
                let pair: Json = self.tuple([&**k, &**v].into_iter()).into();
                let keyed = is_keyed(lir, k, v).then(|| Object::new().set("anyOf", vec![self.of(v), pair.clone()]));
                schema("array").set("items", keyed.map_or(pair, Json::from))
            }
            // `Text` and `Token`: no other is plain data (`model.rs`).
            _ => schema("string"),
        };
        if claims.is_empty() { of } else { of.set("description", claims.join("; ")) }
    }

    fn tuple<'d>(&mut self, items: impl ExactSizeIterator<Item = &'d DTy>) -> Object {
        let size = i128::try_from(items.len()).unwrap_or_default();
        let all: Vec<Json> = items.map(|x| self.of(x)).collect();
        schema("array").set("prefixItems", all).set("minItems", size).set("maxItems", size)
    }

    /// The name of a record or a sum, its schema made with the first use of it.
    fn name(&mut self, t: TypeId) -> String {
        if let Some(name) = self.names.get(&t) {
            return name.clone();
        }
        let d = self.lir.ty(t);
        let own = &d.info.name;
        let taken = |name: &String| self.names.values().any(|n| n == name);
        let mut name = own.clone();
        for n in 2.. {
            if !taken(&name) {
                break;
            }
            name = format!("{own}{n}");
        }
        // Before what it holds, which can be itself.
        self.names.insert(t, name.clone());
        let at = self.named.len();
        self.named.push((name.clone(), Json::from(Object::new())));
        self.named[at].1 = match &d.def {
            TypeDef::Record { fields } => self.fields(fields.iter().map(|f| (f.name.as_str(), &f.check))),
            TypeDef::Sum { variants } => self.sum(variants),
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Object::new().into(),
        };
        name
    }

    /// An `Option` may be left out of a request; an answer has it.
    pub fn fields<'f>(&mut self, fields: impl Iterator<Item = (&'f str, &'f DTy)>) -> Json {
        let (mut each, mut needed) = (Object::new(), Vec::new());
        for (name, d) in fields {
            each = each.set(name, self.of(d));
            if !matches!(base(self.lir, d), DTy::Option(_)) {
                needed.push(Json::from(name));
            }
        }
        let needed = Some(needed).filter(|n| !n.is_empty());
        schema("object").set("properties", each).set_opt("required", needed).set("additionalProperties", false).into()
    }

    fn sum(&mut self, variants: &[Variant]) -> Json {
        let (plain, others): (Vec<&Variant>, Vec<&Variant>) = variants.iter().partition(|v| v.fields.is_empty());
        let names: Vec<Json> = plain.iter().map(|v| Json::from(v.name.as_str())).collect();
        let words = schema("string").set("enum", names);
        if others.is_empty() {
            return words.into();
        }
        let mut all: Vec<Json> = if plain.is_empty() { Vec::new() } else { vec![words.into()] };
        for v in others {
            let inner = self.fields(v.fields.iter().map(|f| (f.name.as_str(), &f.check)));
            let one = schema("object").set("properties", Object::new().set(v.name.as_str(), inner));
            let needed = vec![Json::from(v.name.as_str())];
            all.push(one.set("required", needed).set("additionalProperties", false).into());
        }
        Object::new().set("oneOf", all).into()
    }
}

/// `^-?[0-9]+\.[0-9]{2}`
fn digits(scale: u32) -> String {
    if scale == 0 { "^-?[0-9]+".into() } else { format!("^-?[0-9]+\\.[0-9]{{{scale}}}") }
}

/// The type under its aliases and claims.
fn base<'a>(lir: &'a Lir, d: &'a DTy) -> &'a DTy {
    match d {
        DTy::Where(of, _) | DTy::Len { of, .. } => base(lir, of),
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => base(lir, of),
            _ => d,
        },
        _ => d,
    }
}

fn is_nullable(lir: &Lir, d: &DTy) -> bool {
    matches!(base(lir, d), DTy::Option(_) | DTy::Unit)
}

/// Whether a map may be written as the list of its values, whose first field holds the key.
fn is_keyed(lir: &Lir, key: &DTy, value: &DTy) -> bool {
    let DTy::Named(t) = base(lir, value) else { return false };
    let TypeDef::Record { fields } = &lir.ty(*t).def else { return false };
    fields.first().is_some_and(|f| f.check == *key)
}
