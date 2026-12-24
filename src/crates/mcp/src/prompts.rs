//! What a person begins with: a task and the way through it with these tools. `prompts.json` has them.

use spec_lang_wire::rpc::Fault;
use spec_lang_wire::{Json, Object};

const PROMPTS: &str = include_str!("prompts.json");
/// What an argument is that nobody gave.
const ABSENT: &[(&str, &str)] = &[("since", "HEAD")];

fn all() -> Vec<Json> {
    // The file is this crate's own, and a test reads it.
    Json::parse(PROMPTS).ok().and_then(|all| Some(all.as_arr()?.to_vec())).unwrap_or_default()
}

pub(crate) fn list() -> Json {
    let shown = |prompt: &Json| -> Object {
        let members = prompt.as_obj().into_iter().flat_map(Object::iter).filter(|(key, _)| *key != "text");
        members.map(|(key, value)| (key, value.clone())).collect()
    };
    all().iter().map(shown).collect()
}

/// The prompt `name` with what its `arguments` say.
pub(crate) fn get(name: &str, arguments: &Object) -> Result<Object, Fault> {
    let wrong = |why: String| Fault::new(Fault::PARAMS, why);
    let all = all();
    let is_it = |p: &&Json| p.get("name").and_then(Json::as_str) == Some(name);
    let prompt = all.iter().find(is_it).ok_or_else(|| wrong(format!("Unknown prompt: {name}")))?;
    let lines = prompt.get("text").and_then(Json::as_arr).unwrap_or_default().iter().filter_map(Json::as_str);
    let mut text = lines.collect::<Vec<_>>().join("\n");
    for argument in prompt.get("arguments").and_then(Json::as_arr).unwrap_or_default() {
        let key = argument.get("name").and_then(Json::as_str).unwrap_or_default();
        let given = arguments.get(key).and_then(Json::as_str).map(str::trim).filter(|given| !given.is_empty());
        let absent = ABSENT.iter().find(|(name, _)| *name == key).map(|(_, value)| *value);
        let value = given.or(absent).ok_or_else(|| wrong(format!("`{key}` is missing")))?;
        text = text.replace(&format!("{{{key}}}"), value);
    }
    let content = Object::new().set("type", "text").set("text", text);
    let message = Object::new().set("role", "user").set("content", content);
    let says = prompt.get("description").cloned();
    Ok(Object::new().set_opt("description", says).set("messages", Json::from_iter([message])))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_prompt_has_a_place_for_each_argument_and_no_other() {
        for prompt in all() {
            let lines = prompt.get("text").unwrap().as_arr().unwrap().iter().map(|l| l.as_str().unwrap());
            let text: String = lines.collect::<Vec<_>>().join("\n");
            let arguments = prompt.get("arguments").unwrap().as_arr().unwrap();
            let names = arguments.iter().map(|a| a.get("name").unwrap().as_str().unwrap());
            let left = names.fold(text.clone(), |text, name| {
                assert!(text.contains(&format!("{{{name}}}")), "{name}");
                text.replace(&format!("{{{name}}}"), "")
            });
            assert!(!left.contains('{') && !left.contains('}'), "{left}");
        }
    }
}
