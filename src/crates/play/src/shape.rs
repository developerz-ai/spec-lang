//! The JSON of what the page draws: places in a text, diagnostics, values
//! and worlds. Offsets are UTF-16 code units, the unit of a browser's strings.

use spec_lang_diag::{Diag, Edit, JsonWriter as Json};
use spec_lang_engine::display::show;
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::{Program, TypeDef};
use spec_lang_syntax::{SourceMap, Span};

/// A list as JSON.
pub fn arr<T>(items: impl IntoIterator<Item = T>, f: impl FnMut(T) -> Json) -> Json {
    Json::Arr(items.into_iter().map(f).collect())
}

/// A count as JSON.
pub fn count(n: usize) -> Json {
    Json::Int(i128::try_from(n).unwrap_or(i128::MAX))
}

/// `{file, from, to}`: a span of one of the program's files.
pub fn place(map: &SourceMap, span: Span) -> Json {
    let Some(f) = map.get(span.file) else { return Json::Null };
    let utf16 = |byte: u32| f.text.get(..byte as usize).map_or(0, |s| s.encode_utf16().count());
    Json::obj().set("file", Json::str(&f.path)).set("from", count(utf16(span.lo))).set("to", count(utf16(span.hi)))
}

/// A diagnostic. Its one mechanical fix and its alternatives are one list:
/// each says what it does and holds the edits that do it, none when the
/// answer is for the author to write.
pub fn diagnostic(map: &SourceMap, d: &Diag) -> Json {
    let edits =
        |edits: &[Edit]| arr(edits, |e| Json::obj().set("place", place(map, e.span)).set("text", Json::str(&e.text)));
    let fix = |does: &str, list: &[Edit]| Json::obj().set("does", Json::str(does)).set("edits", edits(list));
    let mut fixes = Vec::new();
    if !d.edits.is_empty() {
        fixes.push(fix(&does(map, &d.edits), &d.edits));
    }
    fixes.extend(d.alternatives.iter().map(|a| fix(&a.does, &a.edits)));
    Json::obj()
        .set("severity", Json::str(d.severity.as_str()))
        .set("code", Json::str(d.code))
        .set("message", Json::str(&d.message))
        .set("place", d.span.map_or(Json::Null, |s| place(map, s)))
        .set_opt("decl", d.decl.as_ref().map(Json::str))
        .set_opt("at", d.at.as_ref().map(Json::str))
        .set_opt("expected", d.expected.as_ref().map(Json::str))
        .set_opt("found", d.found.as_ref().map(Json::str))
        .set("fixes", Json::Arr(fixes))
        .set("notes", arr(&d.notes, Json::str))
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
pub fn value(p: &Program, v: &Value) -> Json {
    let text = Json::obj().set("text", Json::str(show(p, v)));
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
        Json::obj().set("name", Json::str(&f.name)).set("text", Json::str(show(p, v)))
    };
    text.set("head", Json::str(head)).set("fields", arr(names.iter().zip(fields.iter()), field))
}

/// Every place the program can see, with its rows: the states, then what the
/// pretends of its libraries hold (`out.sent`), once they hold something.
pub fn world(it: &Interp<'_>) -> Json {
    let p = it.prog;
    let states =
        p.states.iter().zip(&it.world.states).map(|(s, v)| cell(p, &p.module(s.info.module).name, &s.info.name, v));
    let outside = p.handlers.iter().zip(&it.handlers).flat_map(|(h, held)| {
        let params = h.pretend.iter().flat_map(|x| &x.state);
        params.zip(held).filter(|(_, v)| !is_empty(v)).map(|(x, v)| cell(p, &h.name, &x.name, v))
    });
    Json::Arr(states.chain(outside).collect())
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
fn cell(p: &Program, owner: &str, name: &str, v: &Value) -> Json {
    let row = |key: Option<String>, v: &Value| Json::obj().set_opt("key", key.map(Json::str)).set("value", value(p, v));
    let (holds, rows) = match v {
        Value::Map(m) => ("map", m.iter().map(|(k, v)| row(Some(show(p, k)), v)).collect()),
        Value::Set(xs) => ("set", xs.iter().map(|x| row(None, x)).collect()),
        Value::List(xs) => ("list", xs.iter().enumerate().map(|(i, x)| row(Some(i.to_string()), x)).collect()),
        v => ("one", vec![row(None, v)]),
    };
    Json::obj()
        .set("owner", Json::str(owner))
        .set("name", Json::str(name))
        .set("holds", Json::str(holds))
        .set("rows", Json::Arr(rows))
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
        let place = place(&map, Span::new(id, 9, 10)).to_string();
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
