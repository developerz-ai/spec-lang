//! The JSON of what the page draws: places in a text, diagnostics, values
//! and worlds. Offsets are UTF-16 code units, the unit of a browser's strings.

use spec_lang_diag::{Diag, Edit, Limit, Saw};
use spec_lang_engine::display::{show, show_as};
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::{LabelSet, Program, TypeDef};
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_wire::{Json, Object};

/// A list as JSON.
pub fn arr<T, J: Into<Json>>(items: impl IntoIterator<Item = T>, f: impl FnMut(T) -> J) -> Json {
    items.into_iter().map(f).collect()
}

/// `{file, from, to}`: a span of one of the program's files.
pub fn place(map: &SourceMap, span: Span) -> Option<Object> {
    let f = map.get(span.file)?;
    let utf16 = |byte: u32| f.text.get(..byte as usize).map_or(0, |s| s.encode_utf16().count());
    Some(Object::new().set("file", &f.path).set("from", utf16(span.lo)).set("to", utf16(span.hi)))
}

/// A diagnostic. Its one mechanical fix and its alternatives are one list:
/// each says what it does and holds the edits that do it, none when the
/// answer is for the author to write.
/// Of a counterexample it has the search alone: the page replays the calls itself.
pub fn diagnostic(map: &SourceMap, d: &Diag) -> Object {
    let shrunk = d.counterexample.as_ref().map(|c| Object::new().set("shrunk", vec![c.shrunk.0, c.shrunk.1]));
    let edits = |edits: &[Edit]| arr(edits, |e| Object::new().set("place", place(map, e.span)).set("text", &e.text));
    let fix = |does: &str, list: &[Edit]| Object::new().set("does", does).set("edits", edits(list));
    let mut fixes = Vec::new();
    if !d.edits.is_empty() {
        fixes.push(fix(&does(map, &d.edits), &d.edits));
    }
    fixes.extend(d.alternatives.iter().map(|a| fix(&a.does, &a.edits)));
    Object::new()
        .set("severity", d.severity.as_str())
        .set("code", d.code)
        .set("message", &d.message)
        .set_opt("limit", d.limit.map(Limit::as_str))
        .set("place", d.span.and_then(|s| place(map, s)))
        .set_opt("decl", d.decl.as_ref())
        .set_opt("at", d.at.as_ref())
        .set_opt("expected", d.expected.as_ref())
        .set_opt("found", d.found.as_ref())
        .set_opt("saw", (!d.saw.is_empty()).then(|| arr(&d.saw, Saw::line)))
        .set_opt("counterexample", shrunk)
        .set("fixes", fixes)
        .set("notes", &d.notes)
}

/// What a mechanical fix does, in words.
fn does(map: &SourceMap, edits: &[Edit]) -> String {
    let one = |e: &Edit| {
        let old = map.slice(e.span).trim();
        let new = e.text.trim();
        match (old.is_empty(), new.is_empty()) {
            (true, _) => format!("insert `{new}`"),
            (_, true) => format!("delete `{old}`"),
            _ => format!("replace `{old}` with `{new}`"),
        }
    };
    edits.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// A value: its text, and for a record or a variant with fields each field
/// by name, so that the page can mark the one that changed.
pub fn value(p: &Program, labels: LabelSet, v: &Value) -> Object {
    let text = Object::new().set("text", show_as(p, labels, v));
    if !labels.is_empty() {
        return text;
    }
    let (head, names, fields) = match v {
        Value::Record(t, fields) => match &p.ty(*t).def {
            TypeDef::Record(declared) => (&p.ty(*t).info.name, declared, fields),
            _ => return text,
        },
        Value::Variant(t, tag, fields) if !fields.is_empty() => match &p.ty(*t).def {
            TypeDef::Sum(variants) => match variants.get(*tag as usize) {
                Some(variant) => (&variant.name, &variant.fields, fields),
                None => return text,
            },
            _ => return text,
        },
        _ => return text,
    };
    let field = |(f, v): (&spec_lang_ir::Field, &Value)| {
        Object::new().set("name", f.name.as_str()).set("text", show_as(p, p.labels_of(&f.labels, &f.ty), v))
    };
    text.set("head", head).set("fields", arr(names.iter().zip(fields.iter()), field))
}

/// Every place the program can see, with its rows: the states, then what the
/// pretends of its libraries hold (`out.sent`), once they hold something.
pub fn world(it: &Interp<'_>) -> Json {
    let p = it.prog;
    let states = p
        .states
        .iter()
        .zip(&it.world.states)
        .map(|(s, v)| cell(p, &p.module(s.info.module).name, &s.info.name, p.labels_of(&s.info.labels, &s.ty), v));
    let outside = p.handlers.iter().zip(&it.handlers).flat_map(|(h, held)| {
        let params = h.pretend.into_iter().flat_map(|x| &p.pretend(x).state);
        params
            .zip(held)
            .filter(|(_, v)| !is_empty(v))
            .map(|(x, v)| cell(p, &h.info.name, &x.name, p.labels_of(&x.labels, &x.ty), v))
    });
    states.chain(outside).collect()
}

fn is_empty(v: &Value) -> bool {
    match v {
        Value::List(xs) => xs.is_empty(),
        Value::Set(xs) => xs.is_empty(),
        Value::Map(m) => m.is_empty(),
        Value::Unit => true,
        _ => false,
    }
}

/// `{owner, name, holds, rows: [{key?, value}]}`: one place.
fn cell(p: &Program, owner: &str, name: &str, labels: LabelSet, v: &Value) -> Object {
    let row = |key: Option<String>, v: &Value| Object::new().set_opt("key", key).set("value", value(p, labels, v));
    let (holds, rows) = match v {
        v if !labels.is_empty() => ("one", vec![row(None, v)]),
        Value::Map(m) => ("map", m.iter().map(|(k, v)| row(Some(show(p, k)), v)).collect()),
        Value::Set(xs) => ("set", xs.iter().map(|x| row(None, x)).collect()),
        Value::List(xs) => ("list", xs.iter().enumerate().map(|(i, x)| row(Some(i.to_string()), x)).collect()),
        v => ("one", vec![row(None, v)]),
    };
    Object::new().set("owner", owner).set("name", name).set("holds", holds).set("rows", rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_syntax::SourceFile;

    #[test]
    fn offsets_count_utf16_units() {
        let mut map = SourceMap::new();
        let id = map.add(SourceFile::new("m.slg", "\"é😀\" x", 1));
        // é is 2 bytes and 1 unit, 😀 is 4 bytes and 2 units.
        let place = place(&map, Span::new(id, 9, 10)).unwrap().to_string();
        assert_eq!(place, r#"{"file":"m.slg","from":6,"to":7}"#);
    }

    #[test]
    fn a_fix_and_the_answers_to_a_question_are_one_list() {
        let mut map = SourceMap::new();
        let id = map.add(SourceFile::new("m.slg", "a totl b", 1));
        let d = Diag::error("E-OPEN", Span::new(id, 2, 6), "?")
            .with_edit(Span::new(id, 2, 6), "total")
            .with_alternative("you decide", Vec::new());
        let json = diagnostic(&map, &d).to_string();
        assert!(
            json.contains(r#""does":"replace `totl` with `total`","edits":[{"place":{"file":"m.slg","from":2,"to":6}"#),
            "{json}"
        );
        assert!(json.contains(r#"{"does":"you decide","edits":[]}"#), "{json}");
    }
}
