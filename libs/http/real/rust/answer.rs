//! What an answer is. libs/http/README.md has the tables.

use crate::libs::cli::store::StoreError;
use crate::libs::cli::store::json;
use crate::rt::app::Answers;
use crate::rt::data::{Data, Shape, Ty};
use crate::rt::{Failure, Int};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// JSON; none for a status that has no body.
    pub body: Option<String>,
    pub headers: Vec<(&'static str, String)>,
    /// The name of what went wrong, for the log.
    pub error: Option<Cow<'static, str>>,
}

/// Whoever is told so may ask again after a second.
const AGAIN: (&str, &str) = ("Retry-After", "1");

/// `{"error":"Taken", ..}`: the members after the name are JSON.
pub fn wrong(status: u16, error: impl Into<Cow<'static, str>>, members: &[(&str, String)]) -> Answer {
    let error = error.into();
    let mut body = "{\"error\":".to_string();
    json::text(&mut body, &error);
    for (name, value) in members {
        body.push(',');
        json::text(&mut body, name);
        body.push(':');
        body.push_str(value);
    }
    body.push('}');
    let headers = if status == 503 { vec![(AGAIN.0, AGAIN.1.to_string())] } else { Vec::new() };
    Answer { status, body: Some(body), headers, error: Some(error) }
}

pub fn quoted(text: &str) -> String {
    let mut out = String::new();
    json::text(&mut out, text);
    out
}

/// A request that cannot become a call.
pub fn bad(why: &str, parameter: Option<&str>) -> Answer {
    let mut members: Vec<(&str, String)> = parameter.iter().map(|p| ("parameter", quoted(p))).collect();
    members.push(("why", quoted(why)));
    wrong(400, "BadRequest", &members)
}

/// What a stop is answered with: nothing of it was done, and nobody is told more than that.
pub fn stopped() -> Answer {
    wrong(500, "Stopped", &[])
}

/// The store took nothing, so nothing was done.
pub fn unstored(error: &StoreError) -> Answer {
    if matches!(error, StoreError::Full) { wrong(507, "Full", &[]) } else { wrong(503, "Contended", &[]) }
}

pub fn given(value: &Data, ty: &'static Ty) -> Answer {
    let is_unit = matches!(ty.shape, Shape::Unit);
    let body = (!is_unit).then(|| {
        let mut out = String::new();
        json::encode_whole(&mut out, value, ty);
        out
    });
    Answer { status: if is_unit { 204 } else { 200 }, body, headers: Vec::new(), error: None }
}

/// What an error of the program is answered with: its status, and the name that is said.
pub fn status_of(name: &'static str, answers: &Answers) -> (u16, &'static str) {
    let own = answers.errors.iter().find(|e| e.name == name).and_then(|e| e.status);
    match (own.and_then(|n| u16::try_from(n).ok()), name) {
        (Some(status), _) => (status, name),
        (None, "Missing" | "NotFound") => (404, "NotFound"),
        (None, "Forbidden") => (403, name),
        (None, "Contended") => (503, name),
        (None, _) => (409, name),
    }
}

/// What whoever is refused can be told.
#[derive(Clone, Copy, Debug)]
pub struct Told {
    pub answers: &'static Answers,
    /// `App::sentence`.
    pub sentence: fn(&Failure) -> Option<String>,
}

pub fn refused(failure: &Failure, told: Told) -> Answer {
    let (status, said) = status_of(failure.name, told.answers);
    let error = told.answers.errors.iter().find(|e| e.name == said && !e.fields.is_empty());
    let data = error.and_then(|e| {
        let values = (e.data)(failure)?;
        let mut out = String::new();
        json::object(&mut out, e.fields, &values, Int::MAX).ok()?;
        Some(("data", out))
    });
    let why = (told.sentence)(failure).map(|sentence| ("why", quoted(&sentence)));
    let members: Vec<_> = data.into_iter().chain(why).collect();
    wrong(status, said, &members)
}
