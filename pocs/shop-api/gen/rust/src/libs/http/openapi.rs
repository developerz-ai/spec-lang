//! The document of an app in OpenAPI 3.1, made of its declarations and nothing else. The schemas of its types are the
//! compiler's; every language writes the same bytes.

use super::answer::{quoted, status_of};
use super::routes::{Asked, KeyIn, Place, Route, Routes};
use crate::rt::app::{Answers, App};
use crate::rt::data::Shape;
use crate::rt::program::Program;
use std::collections::BTreeMap;

/// An object of members and their JSON; one that is none is left out.
fn object<'a>(members: impl IntoIterator<Item = (&'a str, Option<String>)>) -> String {
    let member = |(name, json): (&str, Option<String>)| Some(format!("{}:{}", quoted(name), json?));
    format!("{{{}}}", members.into_iter().filter_map(member).collect::<Vec<_>>().join(","))
}

fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn json(schema: String) -> String {
    object([("application/json", Some(object([("schema", Some(schema))])))])
}

fn text(t: &str) -> Option<String> {
    Some(quoted(t))
}

static NONE: Answers = Answers { errors: &[], calls: &[], schemas: "{}" };

pub fn document<P: Program>(app: &'static App<P>, routes: &Routes<P>) -> String {
    let writer = Writer { answers: app.answers.unwrap_or(&NONE), keys: routes.callers.iter().map(|c| c.key).collect() };
    let mut paths: Vec<&str> = Vec::new();
    for route in &routes.all {
        if !paths.contains(&route.path) {
            paths.push(route.path);
        }
    }
    let operations = |path: &str| {
        let own = routes.all.iter().filter(|r| r.path == path);
        let own: Vec<(String, String)> = own.map(|r| (r.method.to_lowercase(), writer.operation(r))).collect();
        object(own.iter().map(|(method, operation)| (method.as_str(), Some(operation.clone()))))
    };
    let paths = object(paths.into_iter().map(|path| (path, Some(operations(path)))));
    let components = object([
        ("schemas", Some(writer.answers.schemas.to_string())),
        ("securitySchemes", (!writer.keys.is_empty()).then(|| writer.security())),
    ]);
    let info = object([("title", text(app.executable)), ("version", text("1"))]);
    let members =
        [("openapi", text("3.1.0")), ("info", Some(info)), ("paths", Some(paths)), ("components", Some(components))];
    format!("{}\n", object(members))
}

/// What a scheme is called in the document.
fn name_of(key: KeyIn) -> String {
    match key {
        KeyIn::Bearer => "bearer".into(),
        KeyIn::Cookie(name) => format!("cookie_{name}"),
        KeyIn::Header(name) => format!("header_{name}"),
    }
}

/// Whether a request has to say it.
fn is_required(asked: &Asked) -> bool {
    match asked.param.ty.shape {
        Shape::List(_) | Shape::Set(_) if asked.from == Place::Query => false,
        Shape::Option(_) => false,
        _ => !asked.param.has_default,
    }
}

struct Writer {
    answers: &'static Answers,
    keys: Vec<KeyIn>,
}

impl Writer {
    fn security(&self) -> String {
        let scheme = |key: KeyIn| match key {
            KeyIn::Bearer => object([("type", text("http")), ("scheme", text("bearer"))]),
            KeyIn::Cookie(name) => object([("type", text("apiKey")), ("in", text("cookie")), ("name", text(name))]),
            KeyIn::Header(name) => object([("type", text("apiKey")), ("in", text("header")), ("name", text(name))]),
        };
        let all: Vec<(String, String)> = self.keys.iter().map(|key| (name_of(*key), scheme(*key))).collect();
        object(all.iter().map(|(name, scheme)| (name.as_str(), Some(scheme.clone()))))
    }

    fn operation<P: Program>(&self, route: &Route<P>) -> String {
        let id = route.called.qualified();
        let (body, words): (Vec<&Asked>, Vec<&Asked>) = route.params.iter().partition(|p| p.from == Place::Body);
        let parameters = (!words.is_empty()).then(|| array(words.iter().map(|p| self.parameter(id, p))));
        object([
            ("operationId", text(id)),
            ("summary", route.called.why().map(quoted)),
            ("parameters", parameters),
            ("requestBody", self.body(id, &body)),
            ("responses", Some(self.responses(route))),
            ("security", route.by.map(|by| self.asked(matches!(by.param.ty.shape, Shape::Option(_))))),
        ])
    }

    fn asked(&self, may_lack: bool) -> String {
        let any = self.keys.iter().map(|key| object([(name_of(*key).as_str(), Some("[]".into()))]));
        array(any.chain(may_lack.then(|| "{}".to_string())))
    }

    fn schema(&self, id: &str, asked: &Asked) -> String {
        let call = self.answers.calls.iter().find(|c| c.qualified == id);
        call.and_then(|c| c.params.get(asked.at)).map_or_else(|| "{}".into(), |s| (*s).to_string())
    }

    fn parameter(&self, id: &str, asked: &Asked) -> String {
        let place = if asked.from == Place::Path { "path" } else { "query" };
        object([
            ("name", text(asked.param.name)),
            ("in", text(place)),
            ("required", Some((asked.from == Place::Path || is_required(asked)).to_string())),
            ("schema", Some(self.schema(id, asked))),
        ])
    }

    fn body(&self, id: &str, params: &[&Asked]) -> Option<String> {
        if params.is_empty() {
            return None;
        }
        let required: Vec<String> = params.iter().filter(|p| is_required(p)).map(|p| quoted(p.param.name)).collect();
        let is_required = !required.is_empty();
        let schema = object([
            ("type", text("object")),
            ("properties", Some(object(params.iter().map(|p| (p.param.name, Some(self.schema(id, p))))))),
            ("required", is_required.then(|| array(required))),
            ("additionalProperties", Some("false".into())),
        ]);
        Some(object([("required", Some(is_required.to_string())), ("content", Some(json(schema)))]))
    }

    fn responses<P: Program>(&self, route: &Route<P>) -> String {
        let call = self.answers.calls.iter().find(|c| c.qualified == route.called.qualified());
        let gives = if matches!(route.called.result().shape, Shape::Unit) {
            ("204".to_string(), object([("description", text("done"))]))
        } else {
            let schema = call.map_or("{}", |c| c.result).to_string();
            ("200".to_string(), object([("description", text("what it gave")), ("content", Some(json(schema)))]))
        };
        let mut all: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
        let mut add = |status: u16, name: &'static str| {
            let names = all.entry(status).or_default();
            if !names.contains(&name) {
                names.push(name);
            }
        };
        if !route.params.is_empty() {
            add(400, "BadRequest");
        }
        if route.by.is_some() {
            add(401, "Unauthorized");
        }
        for name in call.map_or(&[][..], |c| c.fails) {
            let (status, said) = status_of(name, self.answers);
            add(status, said);
        }
        let refusal = |(status, names): (u16, Vec<&str>)| {
            let mut each: Vec<String> = names.iter().map(|name| self.refusal(name)).collect();
            let schema = if each.len() == 1 { each.remove(0) } else { object([("anyOf", Some(array(each)))]) };
            let content = Some(json(schema));
            (status.to_string(), object([("description", text(&names.join(", "))), ("content", content)]))
        };
        let all: Vec<(String, String)> = std::iter::once(gives).chain(all.into_iter().map(refusal)).collect();
        object(all.iter().map(|(status, response)| (status.as_str(), Some(response.clone()))))
    }

    fn refusal(&self, name: &str) -> String {
        let error = self.answers.errors.iter().find(|e| e.name == name);
        let data = error.filter(|e| !e.fields.is_empty());
        let words = |are: bool| are.then(|| object([("type", text("string"))]));
        let is_bad = name == "BadRequest";
        let properties = object([
            ("error", Some(object([("const", text(name))]))),
            ("data", data.map(|e| e.schema.to_string())),
            ("parameter", words(is_bad)),
            ("why", words(is_bad || error.is_some_and(|e| e.says))),
        ]);
        // A sentence that stops is left out.
        let required = std::iter::once("error").chain(data.map(|_| "data")).map(quoted);
        object([("type", text("object")), ("properties", Some(properties)), ("required", Some(array(required)))])
    }
}
