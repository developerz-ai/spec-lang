//! A reply for a model, which reads all of it: what it can do without is left out, and what is too long comes in
//! pieces it asks for. Nothing is cut without saying so.

use spec_lang_ident::{Hash, Space};
use spec_lang_verbs::Reply;
use spec_lang_wire::{Json, Object, sha256};
use std::collections::BTreeMap;

/// The bytes of one text in a reply, and of one piece of a longer one.
const TEXT: usize = 16 * 1024;
/// The bytes of the diagnostics of one reply. The first is always there.
const DIAGNOSTICS: usize = 24 * 1024;

/// The texts that were too long for a reply, by their handles.
#[derive(Default)]
pub(crate) struct Long(BTreeMap<String, String>);

impl Long {
    fn keep(&mut self, text: &str) -> Json {
        let handle = Space::Object.of(Hash(sha256(&[text.as_bytes()]))).to_string();
        self.0.insert(handle.clone(), text.to_string());
        Object::new().set("handle", handle).set("bytes", text.len()).into()
    }

    /// The piece of a kept text that starts at byte `from`, and where the next one does.
    pub(crate) fn piece(&self, handle: &str, from: usize) -> Result<Json, String> {
        let text = self.0.get(handle).ok_or_else(|| format!("no text `{handle}` here: ask for it again"))?;
        let rest = text.get(from..).ok_or_else(|| format!("`from` is a place in {} bytes of text", text.len()))?;
        let end = (0..=TEXT.min(rest.len())).rev().find(|i| rest.is_char_boundary(*i)).unwrap_or(0);
        let next = (end < rest.len()).then_some(from + end);
        Ok(Object::new().set("text", &rest[..end]).set("bytes", text.len()).set_opt("next", next).into())
    }
}

/// `reply` as a tool gives it. `all`: the checks that passed are listed too.
pub(crate) fn brief(mut reply: Reply, all: bool, long: &mut Long) -> Json {
    if reply.verb == "test" && !all {
        reply.result = without_green(&reply.result);
    }
    let whole = reply.json();
    let diagnostics = whole.get("diagnostics").and_then(Json::as_arr).unwrap_or_default();
    let mut room = DIAGNOSTICS;
    let mut said = Vec::new();
    for d in diagnostics {
        let d = long_apart(&without_empty(d), long);
        let size = d.to_string().len();
        if size > room && !said.is_empty() {
            break;
        }
        room = room.saturating_sub(size);
        said.push(d);
    }
    let left_out = diagnostics.len() - said.len();
    let result = whole.get("result").map(|r| long_apart(r, long));
    whole
        .set("result", result)
        .set("diagnostics", said)
        .set_opt("diagnosticsLeftOut", (left_out > 0).then_some(left_out))
        .into()
}

/// The result of `test`: the counts, and of the checks those that did not pass, as `edit` lists them.
fn without_green(result: &Object) -> Object {
    let mut out = Object::new();
    for (key, value) in result.iter() {
        match value.as_arr().filter(|_| key == "checks") {
            None => out = out.set(key, value.clone()),
            Some(checks) => {
                let is_red = |c: &&Json| c.get("status").and_then(Json::as_str) != Some("pass");
                let slim = |c: &Json| -> Object {
                    let kept = ["check", "status", "diagnostic"].into_iter();
                    kept.filter_map(|key| Some((key, c.get(key)?.clone()))).collect()
                };
                let red: Vec<Object> = checks.iter().filter(is_red).map(slim).collect();
                out = out.set_opt("red", (!red.is_empty()).then_some(red));
            }
        }
    }
    out
}

/// A diagnostic without the members that hold nothing.
fn without_empty(d: &Json) -> Json {
    let holds = |(_, v): &(&str, &Json)| **v != Json::Null && !v.as_arr().is_some_and(<[Json]>::is_empty);
    let members = d.as_obj().into_iter().flat_map(Object::iter).filter(holds);
    members.map(|(key, v)| (key, v.clone())).collect::<Object>().into()
}

/// The same with a handle where a text is too long.
fn long_apart(json: &Json, long: &mut Long) -> Json {
    match json {
        Json::Str(text) if text.len() > TEXT => long.keep(text),
        Json::Arr(all) => all.iter().map(|j| long_apart(j, long)).collect(),
        Json::Obj(members) => members.iter().map(|(key, j)| (key, long_apart(j, long))).collect::<Object>().into(),
        other => other.clone(),
    }
}
