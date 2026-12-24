//! The journal of a run in the store: what each step gave, by its place. `libs/cli/real/README.md` says it for every
//! language.

use super::json::{self, Full, Json, member};
use crate::rt::Int;
use crate::rt::data::{Data, ErrorData, Journal, Shape, Ty};
use std::collections::BTreeSet;
use std::sync::Mutex;

static INT: Ty = Ty { name: "Int", shape: Shape::Int, range: None, wanted: "", admits: |_| true };
static TIME: Ty = Ty { name: "Time", shape: Shape::Time(|_| None), range: None, wanted: "", admits: |_| true };

/// `[1,0,2]`.
pub static STEP: Ty = Ty { name: "List[Int]", shape: Shape::List(&INT), range: None, wanted: "", admits: |_| true };

/// An entry after its step: `{"step":[1],"site":"parcels.bring#2","ok":5}`.
pub fn encode(out: &mut String, step: &Data, entry: &Data, journal: &Journal) -> Result<(), Full> {
    out.push_str("{\"step\":");
    json::encode(out, step, &STEP)?;
    if let Data::Variant(site, of) = entry
        && let [(kind, value)] = of.as_slice()
    {
        if !site.is_empty() {
            out.push_str(",\"site\":");
            json::text(out, site);
        }
        out.push(',');
        json::text(out, kind);
        out.push(':');
        match (*kind, value) {
            ("fails", Data::Variant(name, data)) => failure(out, name, data, journal)?,
            ("ok", value) => {
                let gives = journal.sites.iter().find(|(name, _)| name == site).ok_or(Full)?.1;
                json::encode(out, value, gives)?;
            }
            (_, value) => json::encode(out, value, &TIME)?,
        }
    }
    out.push('}');
    Ok(())
}

/// `"NoQuote"`, or its data by names or by places: `{"Lost":{"why":"strike"}}`, `{"Late":[3]}`.
fn failure(out: &mut String, name: &str, data: &[(&str, Data)], journal: &Journal) -> Result<(), Full> {
    let Some(error) = journal.errors.iter().find(|e| e.name == name) else {
        json::text(out, name);
        return Ok(());
    };
    out.push('{');
    json::text(out, name);
    out.push(':');
    let values = data.iter().map(|(_, value)| value);
    if error.is_named {
        json::object(out, error.fields, values, json::LIMIT)?;
    } else {
        json::array(out, error.fields.iter().zip(values), |out, ((_, ty), value)| json::encode(out, value, ty))?;
    }
    out.push('}');
    Ok(())
}

/// The step and the entry; `None` when it is none of the journal.
pub fn decode(v: &Json, journal: &'static Journal) -> Option<(Data, Data)> {
    let members = v.members()?;
    let step = json::decode(member(members, "step")?, &STEP)?;
    if let Some(began) = member(members, "began") {
        let began = json::decode(began, &TIME)?;
        return (members.len() == 2).then(|| (step, Data::Variant("", vec![("began", began)])));
    }
    let Json::Text(site) = member(members, "site")? else { return None };
    let (site, gives) = journal.sites.iter().find(|(name, _)| name == site)?;
    let of = match (member(members, "ok"), member(members, "fails")) {
        (Some(value), None) => ("ok", json::decode(value, gives).filter(|d| (gives.admits)(d))?),
        (None, Some(error)) => ("fails", error_of(error, journal)?),
        _ => return None,
    };
    (members.len() == 3).then(|| (step, Data::Variant(site, vec![of])))
}

fn error_of(v: &Json, journal: &'static Journal) -> Option<Data> {
    let known = |name: &str| journal.errors.iter().find(|e| e.name == name);
    match v {
        // Data that is missing is no error without any.
        Json::Text(name) if known(name).is_none() => Some(Data::Variant(interned(name)?, Vec::new())),
        Json::Object(members) => {
            let [(name, data)] = members.as_slice() else { return None };
            let ErrorData { name, is_named, fields } = known(name)?;
            let values: Vec<&Json> = match data {
                Json::Object(data) if *is_named => {
                    fields.iter().map(|(field, _)| member(data, field)).collect::<Option<_>>()?
                }
                Json::Array(data) if !*is_named => data.iter().collect(),
                _ => return None,
            };
            let size = match data {
                Json::Object(data) => data.len(),
                _ => values.len(),
            };
            let one = |((field, ty), v): (&(&'static str, &'static Ty), &Json)| Some((*field, json::decode(v, ty)?));
            let values: Option<Vec<_>> = fields.iter().zip(values).map(one).collect();
            (size == fields.len()).then_some(Data::Variant(name, values?))
        }
        _ => None,
    }
}

/// The name of an error for as long as the program runs: there are as many as programs that wrote the file have.
fn interned(name: &str) -> Option<&'static str> {
    static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let is_name = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut known = KNOWN.lock().ok().filter(|_| is_name)?;
    if let Some(name) = known.get(name) {
        return Some(name);
    }
    let name: &'static str = Box::leak(name.to_string().into_boxed_str());
    known.insert(name);
    Some(name)
}

/// The numbers of a step.
pub fn step_of(d: &Data) -> Option<Vec<Int>> {
    let Data::List(numbers) = d else { return None };
    numbers.iter().map(|n| if let Data::Int(n) = n { Some(*n) } else { None }).collect()
}
