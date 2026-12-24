//! JSON as a text that a model reads: no quotes, no braces, the lines of a program as they are, and nothing where
//! there is nothing to say.

use spec_lang_wire::{Json, Object};

/// The characters of a line that holds several things.
const LINE: usize = 100;

/// `value` under the word `key`, `depth` steps in.
pub(crate) fn lay(out: &mut String, key: &str, value: &Json, depth: usize) {
    if is_nothing(value) {
        return;
    }
    let pad = "  ".repeat(depth);
    if let Some(line) = on_one_line(value) {
        out.push_str(&format!("{pad}{key}: {line}\n"));
        return;
    }
    out.push_str(&format!("{pad}{key}:\n"));
    match value {
        Json::Str(text) => block(out, text, depth + 1),
        Json::Arr(items) => items.iter().for_each(|item| entry(out, item, depth)),
        Json::Obj(members) => members.iter().for_each(|(key, value)| lay(out, key, value, depth + 1)),
        _ => {}
    }
}

/// A text of several lines, each `depth` steps in.
pub(crate) fn block(out: &mut String, text: &str, depth: usize) {
    let pad = "  ".repeat(depth);
    for line in text.trim_end().lines() {
        out.push_str(format!("{pad}{line}").trim_end());
        out.push('\n');
    }
}

/// An item of a list: behind a dash, what it has more of below it.
fn entry(out: &mut String, item: &Json, depth: usize) {
    let mut own = String::new();
    match (on_one_line(item), item) {
        (Some(line), _) => own = format!("{line}\n"),
        (None, Json::Obj(members)) => members.iter().for_each(|(key, value)| lay(&mut own, key, value, 0)),
        (None, Json::Str(text)) => block(&mut own, text, 0),
        (None, other) => own = format!("{other}\n"),
    }
    let pad = "  ".repeat(depth);
    for (i, line) in own.lines().enumerate() {
        out.push_str(format!("{pad}{}{line}", if i == 0 { "- " } else { "  " }).trim_end());
        out.push('\n');
    }
}

fn is_nothing(value: &Json) -> bool {
    match value {
        Json::Null | Json::Bool(false) => true,
        Json::Str(text) => text.is_empty(),
        Json::Arr(items) => items.is_empty(),
        Json::Obj(members) => members.is_empty(),
        _ => false,
    }
}

fn on_one_line(value: &Json) -> Option<String> {
    let line = match value {
        Json::Str(text) => return (!text.contains('\n')).then(|| text.clone()),
        Json::Arr(items) => {
            let parts: Vec<&str> = items.iter().map(Json::as_str).collect::<Option<_>>()?;
            // What has a comma of its own stands in a line of its own.
            let plain = parts.iter().all(|p| !p.contains([',', '\n']));
            plain.then(|| parts.join(", "))?
        }
        // To be sent as it stands.
        Json::Obj(members) if is_request(members) => return Some(format!("edit {value}")),
        Json::Obj(members) => {
            let said = members.iter().filter(|(_, value)| !is_nothing(value));
            let one = |(key, value): (&str, &Json)| match value {
                Json::Arr(_) | Json::Obj(_) => None,
                value => Some(format!("{key}: {}", on_one_line(value)?)),
            };
            said.map(one).collect::<Option<Vec<_>>>()?.join(", ")
        }
        other => other.to_string(),
    };
    (line.chars().count() <= LINE).then_some(line)
}

fn is_request(members: &Object) -> bool {
    let first = members.get("edits").and_then(Json::as_arr).and_then(<[Json]>::first);
    first.is_some_and(|edit| edit.get("op").is_some())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn what_is_said_is_said_once_and_plainly() {
        let json = r#"{"decl": "m.f", "pub": false, "source": "fn f() = {\n  return 1;\n}", "names": ["m.a", "m.b"],
            "rows": ["(1, 2) -> 3", "(0) -> 1"], "checks": [{"check": "m.t", "kind": "test"}], "gone": [],
            "yes": {"edits": [{"op": "remove", "target": "f"}]}, "deep": {"world": {"n": "1"}, "calls": ["a();\nb();"]}}"#;
        let mut out = String::new();
        Json::parse(json).unwrap().as_obj().unwrap().iter().for_each(|(key, value)| lay(&mut out, key, value, 0));
        let want = "decl: m.f\nsource:\n  fn f() = {\n    return 1;\n  }\nnames: m.a, m.b\nrows:\n- (1, 2) -> 3\n\
                    - (0) -> 1\nchecks:\n- check: m.t, kind: test\nyes: edit {\"edits\":[{\"op\":\"remove\",\"target\":\"f\"}]}\n\
                    deep:\n  world: n: 1\n  calls:\n  - a();\n    b();\n";
        assert_eq!(out, want);
    }
}
