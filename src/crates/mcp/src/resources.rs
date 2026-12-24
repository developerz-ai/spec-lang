//! What a client can put before a model by its address: the language on one page, the lessons, and what the program
//! declares. The tools give the same to a model that asks.

use crate::tools::Tools;
use spec_lang_wire::rpc::Fault;
use spec_lang_wire::{Json, Object};

/// The charter of the language, as the repository has it.
const CARD: &str = include_str!("../../../../docs/idea/01-language-card.md");
const EXPLAINED: &str = "spec-lang://explain/";
const DECLARED: &str = "spec-lang://program/";

/// Address, name, what it is, and whether it is the same for every project.
const ALL: &[(&str, &str, &str, bool)] = &[
    ("spec-lang://card", "card", "the whole language on one page", true),
    ("spec-lang://explain/language", "lessons", "the language in ten small programs that run", true),
    ("spec-lang://program", "program", "every declaration of this project, a line each", false),
];

pub(crate) fn list() -> Json {
    let one = |(uri, name, says, _): &(&str, &str, &str, bool)| {
        Object::new().set("uri", *uri).set("name", *name).set("description", *says).set("mimeType", mime(uri))
    };
    ALL.iter().map(one).collect()
}

pub(crate) fn templates() -> Json {
    let one = |(uri, name, says): (&str, &str, &str)| {
        Object::new().set("uriTemplate", uri).set("name", name).set("description", says).set("mimeType", "text/plain")
    };
    [
        ("spec-lang://explain/{topic}", "topic", "a word of the language, a library or an error code, by a program"),
        ("spec-lang://program/{name}", "declaration", "a declaration or a module of this project: source and checks"),
    ]
    .into_iter()
    .map(one)
    .collect()
}

/// What stands at `uri`, and whether it is the same whatever the program is.
pub(crate) fn read(uri: &str, tools: &mut Tools) -> Result<(Json, bool), Fault> {
    let asked = |tool: &str, arguments: Object, tools: &mut Tools| {
        tools.call(tool, &arguments).filter(|called| !called.failed).map(|called| called.said)
    };
    let text = if uri == ALL[0].0 {
        Some(CARD.to_string())
    } else if uri == ALL[2].0 {
        asked("view", Object::new(), tools)
    } else if let Some(topic) = uri.strip_prefix(EXPLAINED).filter(|t| !t.is_empty()) {
        asked("explain", Object::new().set("topic", decoded(topic)), tools)
    } else {
        let name = uri.strip_prefix(DECLARED).filter(|n| !n.is_empty());
        name.and_then(|name| asked("view", Object::new().set("name", decoded(name)), tools))
    };
    let Some(text) = text else {
        let fault = Fault::new(Fault::PARAMS, "Resource not found");
        return Err(Fault { data: Some(Object::new().set("uri", uri).into()), ..fault });
    };
    let content = Object::new().set("uri", uri).set("mimeType", mime(uri)).set("text", text);
    Ok((Json::from_iter([content]), !uri.starts_with("spec-lang://program")))
}

fn mime(uri: &str) -> &'static str {
    if uri == ALL[0].0 { "text/markdown" } else { "text/plain" }
}

/// `%40guard` is `@guard`.
fn decoded(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let byte = after.get(..2).filter(|_| *first == b'%').and_then(|hex| std::str::from_utf8(hex).ok());
        match byte.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                rest = &after[2..];
            }
            None => {
                out.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::decoded;

    #[test]
    fn an_address_says_any_word() {
        assert_eq!(decoded("%40guard"), "@guard");
        assert_eq!(decoded("..%3D"), "..=");
        assert_eq!(decoded("100%"), "100%");
        assert_eq!(decoded("%zz%4"), "%zz%4");
    }
}
